use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use sound_master_core::{
    db_to_linear, linear_to_db, AppStreamId, AudioApp, AudioBackend, AudioDevice, BackendError,
    BackendEvent, ChannelDspConfig, ChannelId, ChannelMeter, DeviceDirection, DeviceId, Result,
    VirtualChannel,
};
use tokio::sync::{broadcast, RwLock};
use tokio::task::JoinHandle;
use tracing::info;

struct MockState {
    devices: Vec<AudioDevice>,
    apps: Vec<AudioApp>,
    channels: HashMap<ChannelId, VirtualChannel>,
}

/// Deterministic, dependency-free audio backend for tests and UI development.
pub struct MockAudioBackend {
    state: Arc<RwLock<MockState>>,
    events_tx: broadcast::Sender<BackendEvent>,
    meter_task: Option<JoinHandle<()>>,
}

impl Default for MockAudioBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MockAudioBackend {
    pub fn new() -> Self {
        let devices = vec![
            AudioDevice {
                id: DeviceId::new("mock-headset"),
                name: "mock_headset_out".to_string(),
                description: "Gaming Headset (Analog Stereo)".to_string(),
                direction: DeviceDirection::Output,
                is_default: true,
            },
            AudioDevice {
                id: DeviceId::new("mock-speakers"),
                name: "mock_speakers_out".to_string(),
                description: "Desktop Speakers (HDMI)".to_string(),
                direction: DeviceDirection::Output,
                is_default: false,
            },
            AudioDevice {
                id: DeviceId::new("mock-mic"),
                name: "mock_usb_mic".to_string(),
                description: "USB Condenser Microphone".to_string(),
                direction: DeviceDirection::Input,
                is_default: true,
            },
        ];

        let apps = vec![
            AudioApp {
                id: AppStreamId::new("mock-app-cs2"),
                name: "Counter-Strike 2".to_string(),
                binary_name: "cs2".to_string(),
                assigned_channel: Some(ChannelId::new("game")),
                volume: 1.0,
                muted: false,
            },
            AudioApp {
                id: AppStreamId::new("mock-app-discord"),
                name: "Discord".to_string(),
                binary_name: "discord".to_string(),
                assigned_channel: Some(ChannelId::new("chat")),
                volume: 1.0,
                muted: false,
            },
            AudioApp {
                id: AppStreamId::new("mock-app-firefox"),
                name: "Firefox".to_string(),
                binary_name: "firefox".to_string(),
                assigned_channel: Some(ChannelId::new("media")),
                volume: 1.0,
                muted: false,
            },
            AudioApp {
                id: AppStreamId::new("mock-app-spotify"),
                name: "Spotify".to_string(),
                binary_name: "spotify".to_string(),
                assigned_channel: Some(ChannelId::new("media")),
                volume: 0.85,
                muted: false,
            },
        ];

        let (events_tx, _) = broadcast::channel(256);

        Self {
            state: Arc::new(RwLock::new(MockState {
                devices,
                apps,
                channels: HashMap::new(),
            })),
            events_tx,
            meter_task: None,
        }
    }
}

#[async_trait]
impl AudioBackend for MockAudioBackend {
    fn name(&self) -> &'static str {
        "Mock"
    }

    async fn start(&mut self) -> Result<()> {
        info!("starting mock audio backend");
        let state = Arc::clone(&self.state);
        let tx = self.events_tx.clone();

        let handle = tokio::spawn(async move {
            let mut phase: f32 = 0.0;
            let mut interval = tokio::time::interval(Duration::from_millis(33));
            loop {
                interval.tick().await;
                phase += 0.17;

                let guard = state.read().await;
                for (idx, (id, ch)) in guard.channels.iter().enumerate() {
                    let has_active_app = ch.kind.is_input()
                        || guard
                            .apps
                            .iter()
                            .any(|a| a.assigned_channel.as_ref() == Some(id) && !a.muted);

                    let meter = if ch.muted || !has_active_app {
                        ChannelMeter::default()
                    } else {
                        let gain = db_to_linear(ch.volume_db);
                        let offset = idx as f32 * 1.13;
                        let wave_l = ((phase + offset).sin() * 0.5 + 0.5) * 0.45 + 0.08;
                        let wave_r = ((phase * 1.07 + offset + 0.4).sin() * 0.5 + 0.5) * 0.45 + 0.08;
                        let peak_l = (wave_l * gain).clamp(0.0, 1.0);
                        let peak_r = (wave_r * gain).clamp(0.0, 1.0);
                        let mut spectrum_db = [-96.0_f32; sound_master_core::SPECTRUM_BANDS];
                        for (b, slot) in spectrum_db.iter_mut().enumerate() {
                            let bf = b as f32;
                            let tilt = 1.0 - (bf / sound_master_core::SPECTRUM_BANDS as f32) * 0.45;
                            let band_wave = ((phase * 1.4 + offset + bf * 0.55).sin() * 0.5 + 0.5)
                                * tilt
                                * (peak_l + peak_r)
                                * 0.5;
                            *slot = linear_to_db(band_wave);
                        }
                        ChannelMeter {
                            peak_l_db: linear_to_db(peak_l),
                            peak_r_db: linear_to_db(peak_r),
                            rms_l_db: linear_to_db(peak_l * 0.72),
                            rms_r_db: linear_to_db(peak_r * 0.72),
                            spectrum_db,
                        }
                    };

                    let _ = tx.send(BackendEvent::MeterUpdate {
                        channel_id: id.clone(),
                        meter,
                    });
                }
            }
        });

        self.meter_task = Some(handle);
        Ok(())
    }

    async fn stop(&mut self) -> Result<()> {
        if let Some(handle) = self.meter_task.take() {
            handle.abort();
        }
        Ok(())
    }

    async fn list_devices(&self) -> Result<Vec<AudioDevice>> {
        Ok(self.state.read().await.devices.clone())
    }

    async fn list_apps(&self) -> Result<Vec<AudioApp>> {
        Ok(self.state.read().await.apps.clone())
    }

    async fn create_virtual_channel(&self, channel: &VirtualChannel) -> Result<()> {
        self.state
            .write()
            .await
            .channels
            .insert(channel.id.clone(), channel.clone());
        Ok(())
    }

    async fn remove_virtual_channel(&self, id: &ChannelId) -> Result<()> {
        let mut guard = self.state.write().await;
        guard
            .channels
            .remove(id)
            .ok_or_else(|| BackendError::ChannelNotFound(id.clone()))?;
        for app in &mut guard.apps {
            if app.assigned_channel.as_ref() == Some(id) {
                app.assigned_channel = None;
            }
        }
        Ok(())
    }

    async fn route_app(&self, app_id: &AppStreamId, channel_id: &ChannelId) -> Result<()> {
        let mut guard = self.state.write().await;
        if !guard.channels.contains_key(channel_id) {
            return Err(BackendError::ChannelNotFound(channel_id.clone()));
        }
        let app = guard
            .apps
            .iter_mut()
            .find(|a| &a.id == app_id)
            .ok_or_else(|| BackendError::AppNotFound(app_id.clone()))?;
        app.assigned_channel = Some(channel_id.clone());
        let updated = app.clone();
        drop(guard);
        let _ = self.events_tx.send(BackendEvent::AppUpdated(updated));
        Ok(())
    }

    async fn set_channel_target(&self, channel_id: &ChannelId, device_id: &DeviceId) -> Result<()> {
        let mut guard = self.state.write().await;
        if !guard.devices.iter().any(|d| &d.id == device_id) {
            return Err(BackendError::DeviceNotFound(device_id.clone()));
        }
        let ch = guard
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| BackendError::ChannelNotFound(channel_id.clone()))?;
        ch.target_device = Some(device_id.clone());
        Ok(())
    }

    async fn set_channel_volume(&self, channel_id: &ChannelId, volume_db: f32) -> Result<()> {
        let mut guard = self.state.write().await;
        let ch = guard
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| BackendError::ChannelNotFound(channel_id.clone()))?;
        ch.volume_db = volume_db.clamp(-60.0, 12.0);
        Ok(())
    }

    async fn set_channel_mute(&self, channel_id: &ChannelId, muted: bool) -> Result<()> {
        let mut guard = self.state.write().await;
        let ch = guard
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| BackendError::ChannelNotFound(channel_id.clone()))?;
        ch.muted = muted;
        Ok(())
    }

    async fn update_channel_dsp(
        &self,
        channel_id: &ChannelId,
        dsp: &ChannelDspConfig,
    ) -> Result<()> {
        let mut guard = self.state.write().await;
        let ch = guard
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| BackendError::ChannelNotFound(channel_id.clone()))?;
        ch.dsp = dsp.clone();
        Ok(())
    }

    fn subscribe_events(&self) -> broadcast::Receiver<BackendEvent> {
        self.events_tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sound_master_core::config::default_sonar_channels;

    #[tokio::test]
    async fn mock_backend_routes_apps_and_updates_volume() {
        let mut backend = MockAudioBackend::new();
        backend.start().await.expect("start");

        for ch in default_sonar_channels() {
            backend.create_virtual_channel(&ch).await.expect("create");
        }

        let mut rx = backend.subscribe_events();
        backend
            .route_app(&AppStreamId::new("mock-app-firefox"), &ChannelId::new("aux"))
            .await
            .expect("route");

        let apps = backend.list_apps().await.expect("list apps");
        let ff = apps.iter().find(|a| a.binary_name == "firefox").unwrap();
        assert_eq!(ff.assigned_channel, Some(ChannelId::new("aux")));

        backend
            .set_channel_volume(&ChannelId::new("game"), -6.0)
            .await
            .expect("volume");
        backend
            .set_channel_mute(&ChannelId::new("game"), true)
            .await
            .expect("mute");

        // Ensure event stream is live
        let ev = tokio::time::timeout(Duration::from_millis(200), rx.recv())
            .await
            .expect("event timeout")
            .expect("event ok");
        assert!(matches!(
            ev,
            BackendEvent::AppUpdated(_) | BackendEvent::MeterUpdate { .. }
        ));

        backend.stop().await.expect("stop");
    }
}
