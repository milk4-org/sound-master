use iced::Event;
use sound_master_core::{AppStreamId, ChannelId, EqPreset};
use sound_master_ipc::{IpcMessage, IpcRequest};
use tokio::sync::mpsc;

use crate::eq_canvas::EqCanvasEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Mixer,
    Eq,
    Routing,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    RemoveChannel(ChannelId),
    DeletePreset(String),
    DeleteProfile(String),
    ResetAllDefaults,
}

#[derive(Debug, Clone)]
pub struct DraggingApp {
    pub id: AppStreamId,
    pub name: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    IpcConnected(mpsc::UnboundedSender<IpcRequest>),
    IpcDisconnected(String),
    IpcIncoming(IpcMessage),
    GlobalEvent(Event),

    Navigate(NavSection),
    OpenExternalUrl(&'static str),
    SupportClicked,
    DismissBanner,

    // Global Undo / Redo (daemon-backed)
    Undo,
    Redo,

    // Mixer & channels
    SelectChannel(ChannelId),
    SetVolume(ChannelId, f32),
    CommitVolume(ChannelId),
    ToggleMute(ChannelId, bool),
    SetTargetDevice(ChannelId, String),
    NewChannelNameChanged(String),
    AddCustomChannel,
    RequestRemoveChannel(ChannelId),

    // Drag & Drop + Routing
    StartDragApp(AppStreamId, String),
    HoverChannel(Option<ChannelId>),
    DropOnChannel(ChannelId),
    CancelDrag,
    RouteAppDropdown(AppStreamId, String),
    NewRuleBinaryChanged(String),
    NewRuleChannelChanged(String),
    AddRoutingRule,
    DeleteRoutingRule(String),

    // Auto-Profile rules
    ToggleAutoProfile(bool),
    NewAutoProfileBinaryChanged(String),
    NewAutoProfileTargetChanged(String),
    AddAutoProfileRule,
    DeleteAutoProfileRule(String),

    // Profiles
    SwitchProfile(String),
    NewProfileNameChanged(String),
    SaveProfile,
    RequestDeleteProfile(String),

    // Parametric EQ & Presets
    EqCanvas(EqCanvasEvent),
    ToggleEqEnabled(bool),
    ToggleAutoPreamp(bool),
    SetManualPreamp(f32),
    SetSelectedBandFilter(String),
    SetSelectedBandFreq(f32),
    SetSelectedBandGain(f32),
    SetSelectedBandQ(f32),
    ToggleSelectedBandEnabled(bool),
    ResetSelectedPreset,
    LoadEqPreset(String),
    NewPresetNameChanged(String),
    SaveEqPreset,
    RequestDeletePreset(String),
    ImportPresetClicked,
    ExportPresetClicked,
    PresetImported(Result<EqPreset, String>),
    PresetExported(Result<String, String>),

    // Dynamics & Mic AI
    ToggleGate(bool),
    SetGateThreshold(f32),
    SetGateRelease(f32),
    ToggleCompressor(bool),
    SetCompressorThreshold(f32),
    SetCompressorRatio(f32),
    ToggleAiDenoiser(bool),
    SetAiDenoiserStrength(f32),
    ToggleMicMonitor(bool),
    ToggleSpectrum(bool),
    ResetDynamics,

    // Settings actions
    ApplyOutputDeviceAll(String),
    ApplyInputDeviceMic(String),
    SetAllAutoPreamp(bool),
    UnmuteAllChannels,
    OpenConfigFolder,
    RefreshDaemonState,
    RequestResetAllDefaults,
    ToggleDaemonAutostart(bool),
    ToggleTrayAutostart(bool),
}
