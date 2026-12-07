use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use sound_master_core::{
    AppStateSnapshot, AppStreamId, AutoProfileRule, ChannelDspConfig, ChannelId, ChannelKind,
    DeviceId, EqPreset, RoutingRule,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::{broadcast, mpsc, oneshot, Mutex};

use crate::protocol::{
    default_socket_path, IpcEnvelope, IpcMessage, IpcRequest, IpcResponse,
};
use crate::transport::IpcError;

type PendingMap = Arc<Mutex<HashMap<u64, oneshot::Sender<IpcResponse>>>>;

/// High-level, typed async SDK client for controlling `sound-masterd`.
///
/// Multiplexes correlated RPC requests (`get_state`, `set_channel_volume`, `undo`, etc.)
/// over the same Unix socket while exposing a separate `subscribe_events()` broadcast
/// stream for real-time `StateChanged` and 30 FPS `MeterFrame` updates.
#[derive(Clone)]
pub struct SoundMasterClient {
    tx: mpsc::UnboundedSender<IpcEnvelope>,
    pending: PendingMap,
    events_tx: broadcast::Sender<IpcMessage>,
    next_id: Arc<AtomicU64>,
}

impl SoundMasterClient {
    pub async fn connect_default() -> Result<Self, IpcError> {
        Self::connect(&default_socket_path()).await
    }

    pub async fn connect(path: &Path) -> Result<Self, IpcError> {
        let stream = UnixStream::connect(path).await?;
        let (read_half, mut write_half) = stream.into_split();

        let (tx, mut rx) = mpsc::unbounded_channel::<IpcEnvelope>();
        let (events_tx, _) = broadcast::channel::<IpcMessage>(128);
        let pending: PendingMap = Arc::new(Mutex::new(HashMap::new()));

        let pending_reader = Arc::clone(&pending);
        let events_reader = events_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(read_half);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let Ok(msg) = serde_json::from_str::<IpcMessage>(&line) else {
                            continue;
                        };
                        match msg {
                            IpcMessage::Response {
                                id: Some(req_id),
                                response,
                            } => {
                                if let Some(waiter) = pending_reader.lock().await.remove(&req_id) {
                                    let _ = waiter.send(response);
                                }
                            }
                            other => {
                                let _ = events_reader.send(other);
                            }
                        }
                    }
                }
            }
            pending_reader.lock().await.clear();
        });

        tokio::spawn(async move {
            while let Some(env) = rx.recv().await {
                if let Ok(mut s) = serde_json::to_string(&env) {
                    s.push('\n');
                    if write_half.write_all(s.as_bytes()).await.is_err()
                        || write_half.flush().await.is_err()
                    {
                        break;
                    }
                }
            }
        });

        Ok(Self {
            tx,
            pending,
            events_tx,
            next_id: Arc::new(AtomicU64::new(1)),
        })
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<IpcMessage> {
        self.events_tx.subscribe()
    }

    pub async fn call(&self, request: IpcRequest) -> Result<IpcResponse, IpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (resp_tx, resp_rx) = oneshot::channel();
        self.pending.lock().await.insert(id, resp_tx);
        self.tx
            .send(IpcEnvelope {
                id: Some(id),
                request,
            })
            .map_err(|_| IpcError::Closed)?;
        resp_rx.await.map_err(|_| IpcError::Closed)
    }

    pub async fn ping(&self) -> Result<(u32, String, String), IpcError> {
        match self.call(IpcRequest::Ping).await? {
            IpcResponse::Pong {
                protocol_version,
                daemon_version,
                backend_name,
            } => Ok((protocol_version, daemon_version, backend_name)),
            IpcResponse::Error(e) => Err(IpcError::Remote(e)),
            _ => Err(IpcError::UnexpectedResponse),
        }
    }

    pub async fn get_state(&self) -> Result<AppStateSnapshot, IpcError> {
        match self.call(IpcRequest::GetState).await? {
            IpcResponse::State(s) => Ok(*s),
            IpcResponse::Error(e) => Err(IpcError::Remote(e)),
            _ => Err(IpcError::UnexpectedResponse),
        }
    }

    pub async fn undo(&self) -> Result<(), IpcError> {
        expect_ok(self.call(IpcRequest::Undo).await?)
    }

    pub async fn redo(&self) -> Result<(), IpcError> {
        expect_ok(self.call(IpcRequest::Redo).await?)
    }

    pub async fn set_channel_volume(
        &self,
        channel_id: impl Into<String>,
        volume_db: f32,
    ) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::SetChannelVolume {
                channel_id: ChannelId::new(channel_id),
                volume_db,
            })
            .await?,
        )
    }

    pub async fn set_channel_mute(
        &self,
        channel_id: impl Into<String>,
        muted: bool,
    ) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::SetChannelMute {
                channel_id: ChannelId::new(channel_id),
                muted,
            })
            .await?,
        )
    }

    pub async fn set_channel_target(
        &self,
        channel_id: impl Into<String>,
        device_id: impl Into<String>,
    ) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::SetChannelTarget {
                channel_id: ChannelId::new(channel_id),
                device_id: DeviceId::new(device_id),
            })
            .await?,
        )
    }

    pub async fn add_channel(&self, name: impl Into<String>, kind: ChannelKind) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::AddChannel {
                name: name.into(),
                kind,
            })
            .await?,
        )
    }

    pub async fn remove_channel(&self, channel_id: impl Into<String>) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::RemoveChannel {
                channel_id: ChannelId::new(channel_id),
            })
            .await?,
        )
    }

    pub async fn route_app(
        &self,
        app_id: impl Into<String>,
        channel_id: impl Into<String>,
        persist_rule: bool,
    ) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::RouteApp {
                app_id: AppStreamId::new(app_id),
                channel_id: ChannelId::new(channel_id),
                persist_rule,
            })
            .await?,
        )
    }

    pub async fn update_channel_dsp(
        &self,
        channel_id: impl Into<String>,
        dsp: ChannelDspConfig,
    ) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::UpdateChannelDsp {
                channel_id: ChannelId::new(channel_id),
                dsp,
            })
            .await?,
        )
    }

    pub async fn save_eq_preset(&self, preset: EqPreset) -> Result<(), IpcError> {
        expect_ok(self.call(IpcRequest::SaveEqPreset(preset)).await?)
    }

    pub async fn delete_profile(&self, name: impl Into<String>) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::DeleteProfile { name: name.into() })
                .await?,
        )
    }

    pub async fn switch_profile(&self, name: impl Into<String>) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::SwitchProfile { name: name.into() })
                .await?,
        )
    }

    pub async fn add_auto_profile_rule(&self, rule: AutoProfileRule) -> Result<(), IpcError> {
        expect_ok(self.call(IpcRequest::AddAutoProfileRule(rule)).await?)
    }

    pub async fn delete_auto_profile_rule(
        &self,
        binary_match: impl Into<String>,
    ) -> Result<(), IpcError> {
        expect_ok(
            self.call(IpcRequest::DeleteAutoProfileRule {
                binary_match: binary_match.into(),
            })
            .await?,
        )
    }

    pub async fn set_auto_profile_enabled(&self, enabled: bool) -> Result<(), IpcError> {
        expect_ok(self.call(IpcRequest::SetAutoProfileEnabled(enabled)).await?)
    }

    pub async fn add_routing_rule(&self, rule: RoutingRule) -> Result<(), IpcError> {
        expect_ok(self.call(IpcRequest::AddRoutingRule(rule)).await?)
    }
}

fn expect_ok(resp: IpcResponse) -> Result<(), IpcError> {
    match resp {
        IpcResponse::Ok => Ok(()),
        IpcResponse::Error(e) => Err(IpcError::Remote(e)),
        _ => Err(IpcError::UnexpectedResponse),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{parse_incoming_request, PROTOCOL_VERSION};
    use crate::transport::write_json_line;
    use tokio::net::UnixListener;

    #[tokio::test]
    async fn sdk_client_correlates_rpc_alongside_meter_events() {
        let sock = std::env::temp_dir().join(format!("sm-sdk-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);

        let listener = UnixListener::bind(&sock).expect("bind");
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let (r, mut w) = stream.into_split();
            let mut reader = BufReader::new(r);

            // Push an unsolicited meter frame before answering Ping
            write_json_line(&mut w, &IpcMessage::MeterFrame(Vec::new()))
                .await
                .expect("write meter");

            let mut line = String::new();
            reader.read_line(&mut line).await.expect("read");
            let env = parse_incoming_request(&line).expect("parse");
            assert!(matches!(env.request, IpcRequest::Ping));
            write_json_line(
                &mut w,
                &IpcMessage::Response {
                    id: env.id,
                    response: IpcResponse::Pong {
                        protocol_version: PROTOCOL_VERSION,
                        daemon_version: "0.1.0".into(),
                        backend_name: "Mock".into(),
                    },
                },
            )
            .await
            .expect("write pong");
        });

        let client = SoundMasterClient::connect(&sock).await.expect("connect");
        let (ver, daemon_ver, backend) = client.ping().await.expect("ping");
        assert_eq!(ver, PROTOCOL_VERSION);
        assert_eq!(daemon_ver, "0.1.0");
        assert_eq!(backend, "Mock");

        server.await.expect("server join");
        let _ = std::fs::remove_file(&sock);
    }
}
