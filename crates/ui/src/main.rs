mod autostart;
mod eq_canvas;
mod icons;
mod ipc_worker;
mod message;
mod theme;
mod tray;
mod views;
mod widgets;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::keyboard;
use iced::widget::{button, column, container, row, rule, text, Space};
use iced::{Alignment, Element, Event, Font, Length, Size, Subscription, Task, Theme};
use sound_master_core::presets::MAX_EQ_BANDS;
use sound_master_core::{
    AiDenoiserConfig, AppStateSnapshot, AutoProfileRule, ChannelDspConfig, ChannelId, ChannelKind,
    ChannelMeter, CompressorConfig, EqBandConfig, EqFilterType, EqPreset, EqPresetCategory,
    NoiseGateConfig, RoutingRule, VirtualChannel,
};
use sound_master_ipc::{IpcMessage, IpcRequest, IpcResponse};
use tokio::sync::mpsc;

use crate::eq_canvas::EqCanvasEvent;
use crate::ipc_worker::{export_preset_dialog, import_preset_dialog, ipc_worker};
use crate::message::{ConfirmAction, DraggingApp, Message, NavSection};
use crate::theme::{
    banner_container, root_container, subtle_button, ACCENT, DANGER, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::views::eq::parse_filter_label;

const INTER_FONT: &[u8] = include_bytes!("../assets/fonts/Inter.ttf");
const IPC_THROTTLE_MS: u128 = 30;
const DEFAULT_WINDOW_SIZE: Size = Size::new(1344.0, 840.0);
const MIN_WINDOW_SIZE: Size = Size::new(820.0, 580.0);
/// Set this to `Some("https://...")` once the support/donation page is live.
const SUPPORT_URL: Option<&str> = None;

pub fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let application_id = std::env::var("FLATPAK_ID")
        .ok()
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| "sound-master".to_string());

    iced::application(
        SoundMasterApp::boot,
        SoundMasterApp::update,
        SoundMasterApp::view,
    )
    .title("Sound Master")
    .window(iced::window::Settings {
        size: DEFAULT_WINDOW_SIZE,
        min_size: Some(MIN_WINDOW_SIZE),
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id,
            ..Default::default()
        },
        ..Default::default()
    })
    .font(INTER_FONT)
    .default_font(Font::with_name("Inter"))
    .theme(SoundMasterApp::theme)
    .subscription(SoundMasterApp::subscription)
    .run()
}

pub struct SoundMasterApp {
    pub connected: bool,
    pub status_label: String,
    pub banner: Option<(String, bool)>,
    pub ipc_tx: Option<mpsc::UnboundedSender<IpcRequest>>,
    pub snapshot: Option<AppStateSnapshot>,
    pub meters: HashMap<ChannelId, ChannelMeter>,

    pub nav: NavSection,
    pub window_size: Size,
    pub selected_channel: Option<ChannelId>,
    pub selected_band: usize,
    pub show_spectrum: bool,
    pub daemon_autostart: bool,
    pub tray_autostart: bool,
    pub last_loaded_preset: HashMap<ChannelId, String>,

    pub dragging_app: Option<DraggingApp>,
    pub hovered_channel: Option<ChannelId>,
    pub pending_confirm: Option<ConfirmAction>,

    pub new_channel_name: String,
    pub new_profile_name: String,
    pub new_preset_name: String,
    pub new_rule_binary: String,
    pub new_rule_channel: Option<String>,
    pub new_auto_profile_binary: String,
    pub new_auto_profile_target: Option<String>,

    last_dsp_ipc: Instant,
    last_vol_ipc: Instant,
}

impl SoundMasterApp {
    fn boot() -> (Self, Task<Message>) {
        let past = Instant::now() - Duration::from_secs(1);
        let daemon_autostart = autostart::ensure_default_daemon_autostart();
        let tray_autostart = autostart::is_tray_autostart_enabled();
        (
            Self {
                connected: false,
                status_label: "Connecting to daemon...".to_string(),
                banner: None,
                ipc_tx: None,
                snapshot: None,
                meters: HashMap::new(),
                nav: NavSection::Mixer,
                window_size: DEFAULT_WINDOW_SIZE,
                selected_channel: Some(ChannelId::new("game")),
                selected_band: 0,
                show_spectrum: true,
                daemon_autostart,
                tray_autostart,
                last_loaded_preset: HashMap::new(),
                dragging_app: None,
                hovered_channel: None,
                pending_confirm: None,
                new_channel_name: String::new(),
                new_profile_name: String::new(),
                new_preset_name: String::new(),
                new_rule_binary: String::new(),
                new_rule_channel: None,
                new_auto_profile_binary: String::new(),
                new_auto_profile_target: None,
                last_dsp_ipc: past,
                last_vol_ipc: past,
            },
            Task::none(),
        )
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }

    fn send(&self, req: IpcRequest) {
        if let Some(tx) = &self.ipc_tx {
            let _ = tx.send(req);
        }
    }

    pub fn selected_channel_ref(&self) -> Option<&VirtualChannel> {
        let snap = self.snapshot.as_ref()?;
        self.selected_channel
            .as_ref()
            .and_then(|id| snap.channels.iter().find(|c| &c.id == id))
            .or_else(|| snap.channels.first())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::IpcConnected(tx) => {
                self.connected = true;
                self.status_label = "Connected".to_string();
                let _ = tx.send(IpcRequest::GetState);
                self.ipc_tx = Some(tx);
            }
            Message::IpcDisconnected(reason) => {
                self.connected = false;
                self.ipc_tx = None;
                self.status_label = format!("Disconnected ({reason})");
            }
            Message::IpcIncoming(msg) => match msg {
                IpcMessage::Response {
                    response: IpcResponse::State(snap),
                    ..
                }
                | IpcMessage::StateChanged(snap) => {
                    let snap = *snap;
                    if self.selected_channel.is_none()
                        || !snap
                            .channels
                            .iter()
                            .any(|c| Some(&c.id) == self.selected_channel.as_ref())
                    {
                        self.selected_channel = snap.channels.first().map(|c| c.id.clone());
                    }
                    if self.new_rule_channel.is_none() {
                        self.new_rule_channel = snap
                            .channels
                            .iter()
                            .find(|c| !c.kind.is_input())
                            .map(|c| c.name.clone());
                    }
                    if self.new_auto_profile_target.is_none() {
                        self.new_auto_profile_target = snap.profile_names.first().cloned();
                    }
                    self.snapshot = Some(snap);
                    self.clamp_selected_band();
                }
                IpcMessage::Response {
                    response: IpcResponse::Error(err),
                    ..
                } => {
                    self.banner = Some((err, true));
                }
                IpcMessage::Response { .. } => {}
                IpcMessage::MeterFrame(readings) => {
                    for r in readings {
                        self.meters.insert(r.channel_id, r.meter);
                    }
                }
            },
            Message::GlobalEvent(ev) => match ev {
                Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                    if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                        self.dragging_app = None;
                        self.hovered_channel = None;
                        self.pending_confirm = None;
                    } else if modifiers.command() {
                        match key.as_ref() {
                            keyboard::Key::Character("z") | keyboard::Key::Character("Z") => {
                                if modifiers.shift() {
                                    self.send(IpcRequest::Redo);
                                } else {
                                    self.send(IpcRequest::Undo);
                                }
                            }
                            keyboard::Key::Character("y") | keyboard::Key::Character("Y") => {
                                self.send(IpcRequest::Redo);
                            }
                            keyboard::Key::Character("1") => {
                                self.nav = NavSection::Mixer;
                                self.pending_confirm = None;
                            }
                            keyboard::Key::Character("2") => {
                                self.nav = NavSection::Eq;
                                self.pending_confirm = None;
                            }
                            keyboard::Key::Character("3") => {
                                self.nav = NavSection::Routing;
                                self.pending_confirm = None;
                            }
                            keyboard::Key::Character("4") => {
                                self.nav = NavSection::Settings;
                                self.pending_confirm = None;
                            }
                            _ => {}
                        }
                    }
                }
                Event::Window(iced::window::Event::Resized(size)) => {
                    self.window_size = size;
                }
                Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                    if let Some(drag) = self.dragging_app.take()
                        && let Some(target_ch) = self.hovered_channel.take()
                    {
                        self.send(IpcRequest::RouteApp {
                            app_id: drag.id,
                            channel_id: target_ch,
                            persist_rule: true,
                        });
                    }
                    self.hovered_channel = None;
                }
                _ => {}
            },
            Message::Navigate(section) => {
                self.nav = section;
                self.pending_confirm = None;
            }
            Message::OpenExternalUrl(url) => {
                let _ = std::process::Command::new("xdg-open").arg(url).spawn();
            }
            Message::SupportClicked => {
                if let Some(url) = SUPPORT_URL {
                    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
                } else {
                    self.banner = Some(("Support page coming soon.".to_string(), false));
                }
            }
            Message::DismissBanner => self.banner = None,
            Message::Undo => self.send(IpcRequest::Undo),
            Message::Redo => self.send(IpcRequest::Redo),
            Message::SelectChannel(id) => {
                self.selected_channel = Some(id);
                self.pending_confirm = None;
                self.clamp_selected_band();
            }
            Message::SetVolume(id, vol) => {
                if let Some(snap) = &mut self.snapshot
                    && let Some(ch) = snap.channels.iter_mut().find(|c| c.id == id)
                {
                    ch.volume_db = vol;
                }
                if self.last_vol_ipc.elapsed().as_millis() >= IPC_THROTTLE_MS {
                    self.last_vol_ipc = Instant::now();
                    self.send(IpcRequest::SetChannelVolume {
                        channel_id: id,
                        volume_db: vol,
                    });
                }
            }
            Message::CommitVolume(id) => {
                if let Some(snap) = &self.snapshot
                    && let Some(ch) = snap.channels.iter().find(|c| c.id == id)
                {
                    self.last_vol_ipc = Instant::now();
                    self.send(IpcRequest::SetChannelVolume {
                        channel_id: id,
                        volume_db: ch.volume_db,
                    });
                }
            }
            Message::ToggleMute(id, muted) => {
                self.send(IpcRequest::SetChannelMute {
                    channel_id: id,
                    muted,
                });
            }
            Message::SetTargetDevice(ch_id, dev_desc) => {
                if let Some(snap) = &self.snapshot
                    && let Some(dev) = snap.devices.iter().find(|d| d.description == dev_desc)
                {
                    self.send(IpcRequest::SetChannelTarget {
                        channel_id: ch_id,
                        device_id: dev.id.clone(),
                    });
                }
            }
            Message::NewChannelNameChanged(v) => self.new_channel_name = v,
            Message::AddCustomChannel => {
                let name = self.new_channel_name.trim().to_string();
                if !name.is_empty() {
                    self.new_channel_name.clear();
                    self.send(IpcRequest::AddChannel {
                        name,
                        kind: ChannelKind::Custom,
                    });
                }
            }
            Message::RequestRemoveChannel(id) => {
                let action = ConfirmAction::RemoveChannel(id.clone());
                if self.pending_confirm.as_ref() == Some(&action) {
                    self.pending_confirm = None;
                    self.send(IpcRequest::RemoveChannel { channel_id: id });
                } else {
                    self.pending_confirm = Some(action);
                }
            }
            Message::StartDragApp(id, name) => self.dragging_app = Some(DraggingApp { id, name }),
            Message::HoverChannel(ch) => {
                if self.dragging_app.is_some() {
                    self.hovered_channel = ch;
                }
            }
            Message::DropOnChannel(ch_id) => {
                if let Some(drag) = self.dragging_app.take() {
                    self.hovered_channel = None;
                    self.send(IpcRequest::RouteApp {
                        app_id: drag.id,
                        channel_id: ch_id,
                        persist_rule: true,
                    });
                }
            }
            Message::CancelDrag => {
                self.dragging_app = None;
                self.hovered_channel = None;
            }
            Message::RouteAppDropdown(app_id, ch_name) => {
                if let Some(snap) = &self.snapshot
                    && let Some(ch) = snap.channels.iter().find(|c| c.name == ch_name)
                {
                    self.send(IpcRequest::RouteApp {
                        app_id,
                        channel_id: ch.id.clone(),
                        persist_rule: true,
                    });
                }
            }
            Message::NewRuleBinaryChanged(v) => self.new_rule_binary = v,
            Message::NewRuleChannelChanged(v) => self.new_rule_channel = Some(v),
            Message::AddRoutingRule => {
                let binary = self.new_rule_binary.trim().to_string();
                if !binary.is_empty()
                    && let Some(ch_name) = &self.new_rule_channel
                    && let Some(snap) = &self.snapshot
                    && let Some(ch) = snap.channels.iter().find(|c| &c.name == ch_name)
                {
                    self.new_rule_binary.clear();
                    self.send(IpcRequest::AddRoutingRule(RoutingRule {
                        binary_match: binary,
                        channel_id: ch.id.clone(),
                    }));
                }
            }
            Message::DeleteRoutingRule(binary_match) => {
                self.send(IpcRequest::DeleteRoutingRule { binary_match });
            }
            Message::ToggleAutoProfile(enabled) => {
                self.send(IpcRequest::SetAutoProfileEnabled(enabled));
            }
            Message::NewAutoProfileBinaryChanged(v) => self.new_auto_profile_binary = v,
            Message::NewAutoProfileTargetChanged(v) => self.new_auto_profile_target = Some(v),
            Message::AddAutoProfileRule => {
                let binary = self.new_auto_profile_binary.trim().to_string();
                if !binary.is_empty()
                    && let Some(profile_name) = self.new_auto_profile_target.clone()
                {
                    self.new_auto_profile_binary.clear();
                    self.send(IpcRequest::AddAutoProfileRule(AutoProfileRule {
                        binary_match: binary,
                        profile_name,
                        enabled: true,
                    }));
                }
            }
            Message::DeleteAutoProfileRule(binary_match) => {
                self.send(IpcRequest::DeleteAutoProfileRule { binary_match });
            }
            Message::SwitchProfile(name) => self.send(IpcRequest::SwitchProfile { name }),
            Message::NewProfileNameChanged(v) => self.new_profile_name = v,
            Message::SaveProfile => {
                let name = self.new_profile_name.trim().to_string();
                if !name.is_empty() {
                    self.new_profile_name.clear();
                    self.send(IpcRequest::SaveProfile { name: name.clone() });
                    self.banner = Some((format!("Profile '{name}' saved."), false));
                }
            }
            Message::RequestDeleteProfile(name) => {
                let action = ConfirmAction::DeleteProfile(name.clone());
                if self.pending_confirm.as_ref() == Some(&action) {
                    self.pending_confirm = None;
                    self.send(IpcRequest::DeleteProfile { name: name.clone() });
                    self.banner = Some((format!("Profile '{name}' deleted."), false));
                } else {
                    self.pending_confirm = Some(action);
                }
            }
            Message::EqCanvas(ev) => self.handle_eq_canvas(ev),
            Message::ToggleEqEnabled(v) => self.mutate_selected_dsp(true, |d| d.eq_enabled = v),
            Message::ToggleAutoPreamp(v) => self.mutate_selected_dsp(true, |d| d.auto_preamp = v),
            Message::SetManualPreamp(db) => self.mutate_selected_dsp(false, |d| {
                d.auto_preamp = false;
                d.preamp_db = db.clamp(-18.0, 12.0);
            }),
            Message::SetSelectedBandFilter(label) => {
                let idx = self.selected_band;
                let ft = parse_filter_label(&label);
                self.mutate_selected_dsp(true, |d| {
                    if let Some(b) = d.eq_bands.get_mut(idx) {
                        b.filter_type = ft;
                        d.active_preset = None;
                    }
                });
            }
            Message::SetSelectedBandFreq(f) => {
                let idx = self.selected_band;
                self.mutate_selected_dsp(false, |d| {
                    if let Some(b) = d.eq_bands.get_mut(idx) {
                        b.freq_hz = f.clamp(20.0, 20_000.0);
                        d.active_preset = None;
                    }
                });
            }
            Message::SetSelectedBandGain(g) => {
                let idx = self.selected_band;
                self.mutate_selected_dsp(false, |d| {
                    if let Some(b) = d.eq_bands.get_mut(idx) {
                        b.gain_db = g.clamp(-15.0, 15.0);
                        d.active_preset = None;
                    }
                });
            }
            Message::SetSelectedBandQ(q) => {
                let idx = self.selected_band;
                self.mutate_selected_dsp(false, |d| {
                    if let Some(b) = d.eq_bands.get_mut(idx) {
                        b.q = q.clamp(0.2, 12.0);
                        d.active_preset = None;
                    }
                });
            }
            Message::ToggleSelectedBandEnabled(v) => {
                let idx = self.selected_band;
                self.mutate_selected_dsp(true, |d| {
                    if let Some(b) = d.eq_bands.get_mut(idx) {
                        b.enabled = v;
                        d.active_preset = None;
                    }
                });
            }
            Message::ResetSelectedPreset => self.reset_selected_preset(),
            Message::LoadEqPreset(name) => self.load_eq_preset(&name),
            Message::NewPresetNameChanged(v) => self.new_preset_name = v,
            Message::SaveEqPreset => self.save_eq_preset(),
            Message::RequestDeletePreset(name) => {
                let action = ConfirmAction::DeletePreset(name.clone());
                if self.pending_confirm.as_ref() == Some(&action) {
                    self.pending_confirm = None;
                    self.send(IpcRequest::DeleteEqPreset { name });
                } else {
                    self.pending_confirm = Some(action);
                }
            }
            Message::ImportPresetClicked => {
                return Task::perform(import_preset_dialog(), Message::PresetImported);
            }
            Message::ExportPresetClicked => {
                if let Some(ch) = self.selected_channel_ref().cloned() {
                    let preset = EqPreset {
                        name: ch
                            .dsp
                            .active_preset
                            .unwrap_or_else(|| format!("{} EQ", ch.name)),
                        category: EqPresetCategory::Custom,
                        built_in: false,
                        preamp_db: ch.dsp.preamp_db,
                        bands: ch.dsp.eq_bands,
                    };
                    return Task::perform(export_preset_dialog(preset), Message::PresetExported);
                }
            }
            Message::PresetImported(res) => match res {
                Ok(preset) => {
                    let name = preset.name.clone();
                    self.send(IpcRequest::SaveEqPreset(preset.clone()));
                    if let Some(ch_id) = &self.selected_channel {
                        self.last_loaded_preset.insert(ch_id.clone(), name.clone());
                    }
                    self.selected_band = 0;
                    self.mutate_selected_dsp(true, |d| {
                        d.eq_enabled = true;
                        d.eq_bands = preset.bands;
                        d.preamp_db = preset.preamp_db;
                        d.active_preset = Some(name.clone());
                    });
                    self.banner = Some((format!("Imported preset '{name}'."), false));
                }
                Err(msg) if !msg.is_empty() => self.banner = Some((msg, true)),
                Err(_) => {}
            },
            Message::PresetExported(res) => match res {
                Ok(path) => self.banner = Some((format!("Exported preset to {path}."), false)),
                Err(msg) if !msg.is_empty() => self.banner = Some((msg, true)),
                Err(_) => {}
            },
            Message::ToggleGate(v) => self.mutate_selected_dsp(true, |d| d.gate.enabled = v),
            Message::SetGateThreshold(v) => {
                self.mutate_selected_dsp(false, |d| d.gate.threshold_db = v)
            }
            Message::SetGateRelease(v) => {
                self.mutate_selected_dsp(false, |d| d.gate.release_ms = v)
            }
            Message::ToggleCompressor(v) => {
                self.mutate_selected_dsp(true, |d| d.compressor.enabled = v)
            }
            Message::SetCompressorThreshold(v) => {
                self.mutate_selected_dsp(false, |d| d.compressor.threshold_db = v)
            }
            Message::SetCompressorRatio(v) => {
                self.mutate_selected_dsp(false, |d| d.compressor.ratio = v)
            }
            Message::ToggleAiDenoiser(v) => {
                self.mutate_selected_dsp(true, |d| d.ai_denoiser.enabled = v)
            }
            Message::SetAiDenoiserStrength(v) => {
                self.mutate_selected_dsp(false, |d| d.ai_denoiser.strength = v)
            }
            Message::ToggleMicMonitor(v) => {
                self.mutate_selected_dsp(true, |d| d.mic_monitor = v)
            }
            Message::ToggleSpectrum(v) => self.show_spectrum = v,
            Message::ResetDynamics => {
                let is_input = self
                    .selected_channel_ref()
                    .is_some_and(|c| c.kind.is_input());
                self.mutate_selected_dsp(true, |d| {
                    d.ai_denoiser = AiDenoiserConfig::default();
                    d.mic_monitor = false;
                    d.gate = NoiseGateConfig {
                        enabled: is_input,
                        ..NoiseGateConfig::default()
                    };
                    d.compressor = CompressorConfig {
                        enabled: is_input,
                        ..CompressorConfig::default()
                    };
                });
            }
            Message::ApplyOutputDeviceAll(dev_desc) => {
                if let Some(snap) = self.snapshot.clone()
                    && let Some(dev) = snap.devices.iter().find(|d| d.description == dev_desc)
                {
                    for ch in snap.channels.iter().filter(|c| !c.kind.is_input()) {
                        self.send(IpcRequest::SetChannelTarget {
                            channel_id: ch.id.clone(),
                            device_id: dev.id.clone(),
                        });
                    }
                    self.banner = Some((
                        format!("Output device set to '{dev_desc}' for all output channels."),
                        false,
                    ));
                }
            }
            Message::ApplyInputDeviceMic(dev_desc) => {
                if let Some(snap) = self.snapshot.clone()
                    && let Some(dev) = snap.devices.iter().find(|d| d.description == dev_desc)
                    && let Some(mic) = snap.channels.iter().find(|c| c.kind.is_input())
                {
                    self.send(IpcRequest::SetChannelTarget {
                        channel_id: mic.id.clone(),
                        device_id: dev.id.clone(),
                    });
                }
            }
            Message::SetAllAutoPreamp(enabled) => {
                if let Some(snap) = self.snapshot.clone() {
                    for ch in snap.channels {
                        let mut dsp = ch.dsp;
                        dsp.auto_preamp = enabled;
                        self.send(IpcRequest::UpdateChannelDsp {
                            channel_id: ch.id,
                            dsp,
                        });
                    }
                }
            }
            Message::UnmuteAllChannels => {
                if let Some(snap) = self.snapshot.clone() {
                    for ch in snap.channels.into_iter().filter(|c| c.muted) {
                        self.send(IpcRequest::SetChannelMute {
                            channel_id: ch.id,
                            muted: false,
                        });
                    }
                }
            }
            Message::OpenConfigFolder => {
                let path = sound_master_core::AppConfig::default_path();
                if let Some(dir) = path.parent() {
                    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
                }
            }
            Message::RefreshDaemonState => {
                self.send(IpcRequest::GetState);
                self.banner = Some(("Synced state with sound-masterd.".to_string(), false));
            }
            Message::RequestResetAllDefaults => {
                let action = ConfirmAction::ResetAllDefaults;
                if self.pending_confirm.as_ref() == Some(&action) {
                    self.pending_confirm = None;
                    self.last_loaded_preset.clear();
                    self.send(IpcRequest::ResetConfigDefaults);
                    self.banner = Some(("Restored factory defaults (Ctrl+Z to undo).".to_string(), false));
                } else {
                    self.pending_confirm = Some(action);
                }
            }
            Message::ToggleDaemonAutostart(enabled) => match autostart::set_daemon_autostart(enabled) {
                Ok(()) => {
                    self.daemon_autostart = enabled;
                    self.banner = Some((
                        if enabled {
                            "Daemon auto-start on login enabled.".to_string()
                        } else {
                            "Daemon auto-start on login disabled.".to_string()
                        },
                        false,
                    ));
                }
                Err(e) => self.banner = Some((e, true)),
            },
            Message::ToggleTrayAutostart(enabled) => match autostart::set_tray_autostart(enabled) {
                Ok(()) => {
                    self.tray_autostart = enabled;
                    self.banner = Some((
                        if enabled {
                            "UI auto-start on login enabled.".to_string()
                        } else {
                            "UI auto-start on login disabled.".to_string()
                        },
                        false,
                    ));
                }
                Err(e) => self.banner = Some((e, true)),
            },
        }
        Task::none()
    }

    fn handle_eq_canvas(&mut self, ev: EqCanvasEvent) {
        match ev {
            EqCanvasEvent::SelectBand(idx) => self.selected_band = idx,
            EqCanvasEvent::DragBand {
                index,
                freq_hz,
                gain_db,
                commit,
            } => {
                self.selected_band = index;
                self.mutate_selected_dsp(commit, |d| {
                    if let Some(b) = d.eq_bands.get_mut(index) {
                        b.freq_hz = freq_hz.clamp(20.0, 20_000.0);
                        b.gain_db = gain_db.clamp(-15.0, 15.0);
                        d.active_preset = None;
                    }
                });
            }
            EqCanvasEvent::AdjustQ { index, delta } => {
                self.selected_band = index;
                self.mutate_selected_dsp(true, |d| {
                    if let Some(b) = d.eq_bands.get_mut(index) {
                        b.q = (b.q + delta).clamp(0.2, 12.0);
                        d.active_preset = None;
                    }
                });
            }
            EqCanvasEvent::AddBand { freq_hz, gain_db } => {
                let count = self
                    .selected_channel_ref()
                    .map(|c| c.dsp.eq_bands.len())
                    .unwrap_or(0);
                if count >= MAX_EQ_BANDS {
                    self.banner = Some((
                        format!("Maximum of {MAX_EQ_BANDS} EQ bands reached."),
                        false,
                    ));
                } else {
                    self.selected_band = count;
                    self.mutate_selected_dsp(true, |d| {
                        d.eq_bands.push(EqBandConfig {
                            enabled: true,
                            filter_type: EqFilterType::Peak,
                            freq_hz: freq_hz.clamp(20.0, 20_000.0),
                            gain_db: gain_db.clamp(-15.0, 15.0),
                            q: 1.0,
                        });
                        d.active_preset = None;
                    });
                }
            }
            EqCanvasEvent::RemoveOrResetBand(index) => {
                self.mutate_selected_dsp(true, |d| {
                    if d.eq_bands.len() <= 1 {
                        if let Some(b) = d.eq_bands.first_mut() {
                            b.gain_db = 0.0;
                        }
                    } else if index < d.eq_bands.len() {
                        d.eq_bands.remove(index);
                    }
                    d.active_preset = None;
                });
                self.clamp_selected_band();
            }
        }
    }

    fn reset_selected_preset(&mut self) {
        let Some(ch) = self.selected_channel_ref().cloned() else {
            return;
        };
        let target_name = ch
            .dsp
            .active_preset
            .clone()
            .or_else(|| self.last_loaded_preset.get(&ch.id).cloned());
        let matching = target_name.as_deref().and_then(|name| {
            self.snapshot
                .as_ref()
                .and_then(|s| {
                    s.eq_presets
                        .iter()
                        .find(|p| p.name == name && p.applies_to_channel(ch.kind))
                })
                .cloned()
        });

        self.selected_band = 0;
        if let Some(p) = matching {
            self.last_loaded_preset.insert(ch.id, p.name.clone());
            self.mutate_selected_dsp(true, |d| {
                d.eq_enabled = true;
                d.eq_bands = p.bands;
                d.preamp_db = p.preamp_db;
                d.active_preset = Some(p.name);
            });
        } else {
            self.last_loaded_preset.remove(&ch.id);
            let flat = ChannelDspConfig::default_5band().eq_bands;
            self.mutate_selected_dsp(true, |d| {
                d.eq_enabled = true;
                d.eq_bands = flat;
                d.preamp_db = 0.0;
                d.active_preset = Some("Flat".to_string());
            });
        }
    }

    fn load_eq_preset(&mut self, name: &str) {
        let preset = self
            .snapshot
            .as_ref()
            .and_then(|s| s.eq_presets.iter().find(|p| p.name == name))
            .cloned();
        if let Some(p) = preset {
            if let Some(ch_id) = &self.selected_channel {
                self.last_loaded_preset.insert(ch_id.clone(), p.name.clone());
            }
            self.selected_band = 0;
            self.mutate_selected_dsp(true, |d| {
                d.eq_enabled = true;
                d.eq_bands = p.bands;
                d.preamp_db = p.preamp_db;
                d.active_preset = Some(p.name);
            });
        }
    }

    fn save_eq_preset(&mut self) {
        let name = self.new_preset_name.trim().to_string();
        if name.is_empty() {
            self.banner = Some(("Enter a preset name before saving.".to_string(), true));
            return;
        }
        if let Some(ch) = self.selected_channel_ref().cloned() {
            self.new_preset_name.clear();
            let preset = EqPreset {
                name: name.clone(),
                category: EqPresetCategory::Custom,
                built_in: false,
                preamp_db: ch.dsp.preamp_db,
                bands: ch.dsp.eq_bands,
            };
            self.send(IpcRequest::SaveEqPreset(preset));
            self.last_loaded_preset.insert(ch.id, name.clone());
            self.mutate_selected_dsp(true, |d| d.active_preset = Some(name.clone()));
            self.banner = Some((format!("Preset '{name}' saved."), false));
        }
    }

    fn clamp_selected_band(&mut self) {
        let len = self
            .selected_channel_ref()
            .map(|c| c.dsp.eq_bands.len())
            .unwrap_or(0);
        if len == 0 {
            self.selected_band = 0;
        } else if self.selected_band >= len {
            self.selected_band = len - 1;
        }
    }

    fn mutate_selected_dsp(&mut self, force_send: bool, f: impl FnOnce(&mut ChannelDspConfig)) {
        let Some(ch_id) = self.selected_channel.clone() else {
            return;
        };
        let mut updated = None;
        if let Some(snap) = &mut self.snapshot
            && let Some(ch) = snap.channels.iter_mut().find(|c| c.id == ch_id)
        {
            f(&mut ch.dsp);
            updated = Some(ch.dsp.clone());
        }
        if let Some(dsp) = updated
            && (force_send || self.last_dsp_ipc.elapsed().as_millis() >= IPC_THROTTLE_MS)
        {
            self.last_dsp_ipc = Instant::now();
            self.send(IpcRequest::UpdateChannelDsp {
                channel_id: ch_id,
                dsp,
            });
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(ipc_worker),
            iced::event::listen().map(Message::GlobalEvent),
        ])
    }

    fn view(&self) -> Element<'_, Message> {
        let rail = views::sidebar::view_nav_rail(self);
        let header = views::sidebar::view_header(self);

        let mut workspace = column![header, rule::horizontal(1)].spacing(12);

        if let Some((msg, is_error)) = &self.banner {
            workspace = workspace.push(
                container(
                    row![
                        text(msg)
                            .size(12)
                            .color(if *is_error { DANGER } else { TEXT_PRIMARY }),
                        Space::new().width(Length::Fill),
                        button(text("Dismiss").size(11))
                            .on_press(Message::DismissBanner)
                            .style(subtle_button),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .style(banner_container(*is_error)),
            );
        }

        let body: Element<'_, Message> = match &self.snapshot {
            Some(snap) => match self.nav {
                NavSection::Mixer => views::mixer::view_mixer_dashboard(self, snap),
                NavSection::Eq => views::eq::view_eq_focus(self, snap),
                NavSection::Routing => views::routing::view_routing_focus(self, snap),
                NavSection::Settings => views::settings::view_settings(self, snap),
            },
            None => container(
                column![
                    text("Waiting for sound-masterd daemon")
                        .size(18)
                        .color(TEXT_PRIMARY),
                    text("Start the background service in a terminal:")
                        .size(13)
                        .color(TEXT_SECONDARY),
                    text("cargo run -p sound-master-daemon -- --backend pipewire")
                        .size(13)
                        .color(ACCENT),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into(),
        };

        workspace = workspace.push(body);

        container(row![
            rail,
            container(workspace)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(16),
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(root_container)
        .into()
    }
}
