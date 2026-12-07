mod state;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock as StdRwLock};
use std::time::Duration;

use clap::{Parser, ValueEnum};
use sound_master_backend_mock::MockAudioBackend;
use sound_master_backend_pipewire::PipeWireAudioBackend;
use sound_master_core::{AppConfig, AudioBackend, BackendEvent, ChannelId, ChannelMeter};
use sound_master_ipc::protocol::parse_incoming_request;
use sound_master_ipc::transport::write_json_line;
use sound_master_ipc::{default_socket_path, ChannelMeterReading, IpcMessage, IpcResponse};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{broadcast, Notify, RwLock};
use tracing::{error, info, warn};

use crate::state::DaemonState;

type MeterStore = Arc<StdRwLock<HashMap<ChannelId, ChannelMeter>>>;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BackendChoice {
    Pipewire,
    Mock,
}

#[derive(Debug, Parser)]
#[command(name = "sound-masterd", about = "Sound Master background audio daemon")]
struct Cli {
    /// Audio backend to run
    #[arg(long, value_enum, default_value_t = BackendChoice::Pipewire)]
    backend: BackendChoice,

    /// Custom Unix domain socket path
    #[arg(long)]
    socket: Option<PathBuf>,

    /// Custom config file path
    #[arg(long)]
    config: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sound_master=debug".into()),
        )
        .init();

    let cli = Cli::parse();
    let config_path = cli.config.unwrap_or_else(AppConfig::default_path);
    let socket_path = cli.socket.unwrap_or_else(default_socket_path);

    let config = AppConfig::load_or_default(&config_path)?;
    info!(
        "loaded config from {} (active profile: '{}')",
        config_path.display(),
        config.active_profile
    );

    let mut backend: Box<dyn AudioBackend> = match cli.backend {
        BackendChoice::Pipewire => Box::new(PipeWireAudioBackend::new()),
        BackendChoice::Mock => Box::new(MockAudioBackend::new()),
    };

    backend.start().await?;
    let mut backend_events = backend.subscribe_events();

    let backend_arc: Arc<dyn AudioBackend> = Arc::from(backend);
    let state = Arc::new(RwLock::new(
        DaemonState::initialize(Arc::clone(&backend_arc), config).await?,
    ));

    // Dedicated lock-free-from-RPC meter store so 30 FPS meter writes never contend with commands.
    let meters: MeterStore = Arc::new(StdRwLock::new(HashMap::new()));
    let save_notify = Arc::new(Notify::new());
    let (ipc_broadcast_tx, _) = broadcast::channel::<IpcMessage>(128);

    // Debounced atomic config saver (500 ms window, offloaded to blocking threadpool).
    let state_saver = Arc::clone(&state);
    let notify_saver = Arc::clone(&save_notify);
    let save_path = config_path.clone();
    tokio::spawn(async move {
        loop {
            notify_saver.notified().await;
            tokio::time::sleep(Duration::from_millis(500)).await;
            let pending = state_saver.write().await.take_dirty_config();
            if let Some(cfg) = pending {
                let path = save_path.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    if let Err(e) = cfg.save(&path) {
                        warn!("failed to persist config: {e}");
                    }
                })
                .await;
            }
        }
    });

    // Background task: forward backend events and broadcast 30 FPS meter frames.
    let state_ev = Arc::clone(&state);
    let meters_ev = Arc::clone(&meters);
    let tx_ev = ipc_broadcast_tx.clone();
    tokio::spawn(async move {
        let mut meter_tick = tokio::time::interval(Duration::from_millis(33));
        loop {
            tokio::select! {
                ev = backend_events.recv() => {
                    match ev {
                        Ok(BackendEvent::MeterUpdate { channel_id, meter }) => {
                            if let Ok(mut guard) = meters_ev.write() {
                                guard.insert(channel_id, meter);
                            }
                        }
                        Ok(other) => {
                            let snapshot = state_ev.write().await.handle_backend_event(other).await;
                            if let Some(snap) = snapshot {
                                let _ = tx_ev.send(IpcMessage::StateChanged(Box::new(snap)));
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = meter_tick.tick() => {
                    if tx_ev.receiver_count() > 0
                        && let Ok(guard) = meters_ev.read()
                        && !guard.is_empty()
                    {
                        let batch: Vec<ChannelMeterReading> = guard
                            .iter()
                            .map(|(channel_id, &meter)| ChannelMeterReading {
                                channel_id: channel_id.clone(),
                                meter,
                            })
                            .collect();
                        let _ = tx_ev.send(IpcMessage::MeterFrame(batch));
                    }
                }
            }
        }
    });

    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }
    if let Some(parent) = socket_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let listener = UnixListener::bind(&socket_path)?;
    info!(
        "sound-masterd listening on {} (backend: {})",
        socket_path.display(),
        backend_arc.name()
    );

    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            accept = listener.accept() => {
                match accept {
                    Ok((stream, _)) => {
                        let st = Arc::clone(&state);
                        let bcast_tx = ipc_broadcast_tx.clone();
                        let bcast_rx = ipc_broadcast_tx.subscribe();
                        let notify = Arc::clone(&save_notify);
                        tokio::spawn(async move {
                            handle_client(stream, st, bcast_tx, bcast_rx, notify).await;
                        });
                    }
                    Err(e) => error!("unix accept error: {e}"),
                }
            }
            _ = &mut shutdown => {
                info!("received Ctrl+C, flushing config and shutting down sound-masterd");
                break;
            }
        }
    }

    // Final synchronous flush so no debounced change is lost on shutdown.
    let cfg = state.read().await.config_clone();
    if let Err(e) = cfg.save(&config_path) {
        warn!("final config flush failed: {e}");
    }
    let _ = std::fs::remove_file(&socket_path);
    Ok(())
}

async fn handle_client(
    stream: UnixStream,
    state: Arc<RwLock<DaemonState>>,
    bcast_tx: broadcast::Sender<IpcMessage>,
    mut bcast_rx: broadcast::Receiver<IpcMessage>,
    save_notify: Arc<Notify>,
) {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();

    loop {
        line.clear();
        tokio::select! {
            read_res = reader.read_line(&mut line) => {
                match read_res {
                    Ok(0) => break,
                    Ok(_) => {
                        match parse_incoming_request(&line) {
                            Ok(env) => {
                                let (resp, state_changed) = state.write().await.handle_request(env.request).await;
                                if state_changed.is_some() {
                                    save_notify.notify_one();
                                }
                                let msg = IpcMessage::Response { id: env.id, response: resp };
                                if write_json_line(&mut write_half, &msg).await.is_err() {
                                    break;
                                }
                                if let Some(snap) = state_changed {
                                    let _ = bcast_tx.send(IpcMessage::StateChanged(Box::new(snap)));
                                }
                            }
                            Err(e) => {
                                warn!("invalid IPC request: {e}");
                                let err = IpcMessage::Response {
                                    id: None,
                                    response: IpcResponse::Error(e.to_string()),
                                };
                                if write_json_line(&mut write_half, &err).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            ev = bcast_rx.recv() => {
                match ev {
                    Ok(msg) => {
                        if write_json_line(&mut write_half, &msg).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}
