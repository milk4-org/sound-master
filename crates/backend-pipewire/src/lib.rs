mod pw_thread;

use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;

use async_trait::async_trait;
use sound_master_core::{
    AppStreamId, AudioApp, AudioBackend, AudioDevice, BackendError, BackendEvent, ChannelDspConfig,
    ChannelId, DeviceId, Result, VirtualChannel,
};
use tokio::sync::broadcast;
use tracing::info;

use crate::pw_thread::{PwCommand, SharedPwState};

/// PipeWire implementation of `AudioBackend`.
///
/// Runs a dedicated `libpipewire` MainLoop on a background OS thread and
/// communicates with the async Tokio runtime via lock-free / channel messaging.
pub struct PipeWireAudioBackend {
    shared: Arc<RwLock<SharedPwState>>,
    events_tx: broadcast::Sender<BackendEvent>,
    cmd_tx: Option<pipewire::channel::Sender<PwCommand>>,
    thread: Option<JoinHandle<()>>,
}

impl Default for PipeWireAudioBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PipeWireAudioBackend {
    pub fn new() -> Self {
        let (events_tx, _) = broadcast::channel(256);
        Self {
            shared: Arc::new(RwLock::new(SharedPwState::default())),
            events_tx,
            cmd_tx: None,
            thread: None,
        }
    }

    fn send_cmd(&self, cmd: PwCommand) -> Result<()> {
        let tx = self
            .cmd_tx
            .as_ref()
            .ok_or_else(|| BackendError::Connection("pipewire backend not started".into()))?;
        tx.send(cmd)
            .map_err(|_| BackendError::Connection("pipewire loop channel closed".into()))
    }
}

#[async_trait]
impl AudioBackend for PipeWireAudioBackend {
    fn name(&self) -> &'static str {
        "PipeWire"
    }

    async fn start(&mut self) -> Result<()> {
        info!("starting PipeWire audio backend");
        let (cmd_tx, cmd_rx) = pipewire::channel::channel::<PwCommand>();
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<std::result::Result<(), String>>();

        let shared = Arc::clone(&self.shared);
        let events_tx = self.events_tx.clone();

        let handle = std::thread::Builder::new()
            .name("sound-master-pw".to_string())
            .spawn(move || {
                pw_thread::run_pipewire_loop(cmd_rx, shared, events_tx, ready_tx);
            })
            .map_err(|e| BackendError::Connection(format!("failed to spawn pw thread: {e}")))?;

        match ready_rx.await {
            Ok(Ok(())) => {
                self.cmd_tx = Some(cmd_tx);
                self.thread = Some(handle);
                Ok(())
            }
            Ok(Err(msg)) => Err(BackendError::Connection(msg)),
            Err(_) => Err(BackendError::Connection(
                "pipewire thread exited before ready".into(),
            )),
        }
    }

    async fn stop(&mut self) -> Result<()> {
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(PwCommand::Shutdown);
        }
        if let Some(handle) = self.thread.take() {
            let _ = tokio::task::spawn_blocking(move || {
                let _ = handle.join();
            })
            .await;
        }
        Ok(())
    }

    async fn list_devices(&self) -> Result<Vec<AudioDevice>> {
        let guard = self
            .shared
            .read()
            .map_err(|_| BackendError::Operation("poisoned state lock".into()))?;
        Ok(guard.devices.values().cloned().collect())
    }

    async fn list_apps(&self) -> Result<Vec<AudioApp>> {
        let guard = self
            .shared
            .read()
            .map_err(|_| BackendError::Operation("poisoned state lock".into()))?;
        Ok(guard.apps.values().cloned().collect())
    }

    async fn create_virtual_channel(&self, channel: &VirtualChannel) -> Result<()> {
        self.send_cmd(PwCommand::CreateChannel(channel.clone()))
    }

    async fn remove_virtual_channel(&self, id: &ChannelId) -> Result<()> {
        self.send_cmd(PwCommand::RemoveChannel(id.clone()))
    }

    async fn route_app(&self, app_id: &AppStreamId, channel_id: &ChannelId) -> Result<()> {
        self.send_cmd(PwCommand::RouteApp {
            app_id: app_id.clone(),
            channel_id: channel_id.clone(),
        })
    }

    async fn set_channel_target(&self, channel_id: &ChannelId, device_id: &DeviceId) -> Result<()> {
        self.send_cmd(PwCommand::SetChannelTarget {
            channel_id: channel_id.clone(),
            device_id: device_id.clone(),
        })
    }

    async fn set_channel_volume(&self, channel_id: &ChannelId, volume_db: f32) -> Result<()> {
        self.send_cmd(PwCommand::SetChannelVolume {
            channel_id: channel_id.clone(),
            volume_db,
        })
    }

    async fn set_channel_mute(&self, channel_id: &ChannelId, muted: bool) -> Result<()> {
        self.send_cmd(PwCommand::SetChannelMute {
            channel_id: channel_id.clone(),
            muted,
        })
    }

    async fn update_channel_dsp(
        &self,
        channel_id: &ChannelId,
        dsp: &ChannelDspConfig,
    ) -> Result<()> {
        self.send_cmd(PwCommand::UpdateChannelDsp {
            channel_id: channel_id.clone(),
            dsp: dsp.clone(),
        })
    }

    fn subscribe_events(&self) -> broadcast::Receiver<BackendEvent> {
        self.events_tx.subscribe()
    }
}
