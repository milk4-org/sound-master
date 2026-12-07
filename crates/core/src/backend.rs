use async_trait::async_trait;
use thiserror::Error;
use tokio::sync::broadcast;

use crate::model::{
    AppStreamId, AudioApp, AudioDevice, ChannelDspConfig, ChannelId, ChannelMeter, DeviceId,
    VirtualChannel,
};

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("backend connection failed: {0}")]
    Connection(String),
    #[error("channel not found: {0}")]
    ChannelNotFound(ChannelId),
    #[error("device not found: {0}")]
    DeviceNotFound(DeviceId),
    #[error("app stream not found: {0}")]
    AppNotFound(AppStreamId),
    #[error("backend operation failed: {0}")]
    Operation(String),
}

pub type Result<T> = std::result::Result<T, BackendError>;

#[derive(Debug, Clone)]
pub enum BackendEvent {
    DeviceAdded(AudioDevice),
    DeviceRemoved(DeviceId),
    AppAdded(AudioApp),
    AppUpdated(AudioApp),
    AppRemoved(AppStreamId),
    MeterUpdate {
        channel_id: ChannelId,
        meter: ChannelMeter,
    },
    ChannelMuteChanged {
        channel_id: ChannelId,
        muted: bool,
    },
    Error(String),
}

/// Platform-agnostic audio routing and virtual mixer backend.
///
/// Methods are expressed in domain terms rather than PipeWire/PulseAudio/WASAPI
/// primitives so new backends can be plugged in without touching core, DSP, or UI.
#[async_trait]
pub trait AudioBackend: Send + Sync {
    fn name(&self) -> &'static str;

    async fn start(&mut self) -> Result<()>;
    async fn stop(&mut self) -> Result<()>;

    async fn list_devices(&self) -> Result<Vec<AudioDevice>>;
    async fn list_apps(&self) -> Result<Vec<AudioApp>>;

    async fn create_virtual_channel(&self, channel: &VirtualChannel) -> Result<()>;
    async fn remove_virtual_channel(&self, id: &ChannelId) -> Result<()>;

    async fn route_app(&self, app_id: &AppStreamId, channel_id: &ChannelId) -> Result<()>;
    async fn set_channel_target(&self, channel_id: &ChannelId, device_id: &DeviceId) -> Result<()>;
    async fn set_channel_volume(&self, channel_id: &ChannelId, volume_db: f32) -> Result<()>;
    async fn set_channel_mute(&self, channel_id: &ChannelId, muted: bool) -> Result<()>;
    async fn update_channel_dsp(
        &self,
        channel_id: &ChannelId,
        dsp: &ChannelDspConfig,
    ) -> Result<()>;

    fn subscribe_events(&self) -> broadcast::Receiver<BackendEvent>;
}
