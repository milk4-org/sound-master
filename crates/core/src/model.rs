use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChannelId(pub String);

impl ChannelId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl fmt::Display for ChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub String);

impl DeviceId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AppStreamId(pub String);

impl AppStreamId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl fmt::Display for AppStreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevice {
    pub id: DeviceId,
    pub name: String,
    pub description: String,
    pub direction: DeviceDirection,
    pub is_default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChannelKind {
    Master,
    Game,
    Chat,
    Media,
    Aux,
    Mic,
    Custom,
}

impl ChannelKind {
    pub fn is_input(self) -> bool {
        matches!(self, ChannelKind::Mic)
    }

    pub fn is_removable(self) -> bool {
        matches!(self, ChannelKind::Custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqFilterType {
    LowShelf,
    Peak,
    HighShelf,
    HighPass,
    LowPass,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqBandConfig {
    pub enabled: bool,
    pub filter_type: EqFilterType,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoiseGateConfig {
    pub enabled: bool,
    pub threshold_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
}

impl Default for NoiseGateConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -42.0,
            attack_ms: 5.0,
            hold_ms: 60.0,
            release_ms: 150.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompressorConfig {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_gain_db: f32,
}

impl Default for CompressorConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -18.0,
            ratio: 3.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            makeup_gain_db: 2.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiDenoiserConfig {
    pub enabled: bool,
    /// Denoising strength in [0.0, 1.0]. Used by DeepFilterNet in Phase 2.
    pub strength: f32,
}

impl Default for AiDenoiserConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            strength: 0.8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelDspConfig {
    pub eq_enabled: bool,
    pub eq_bands: Vec<EqBandConfig>,
    /// Global pre-amplification gain in dB applied before EQ/dynamics to prevent clipping.
    #[serde(default)]
    pub preamp_db: f32,
    /// When enabled, automatically attenuates input by the maximum EQ boost.
    #[serde(default)]
    pub auto_preamp: bool,
    /// Name of the currently loaded EQ preset, if any.
    #[serde(default)]
    pub active_preset: Option<String>,
    /// When enabled on an input (Mic) channel, routes processed mic audio to headphones for live tuning.
    #[serde(default)]
    pub mic_monitor: bool,
    pub gate: NoiseGateConfig,
    pub compressor: CompressorConfig,
    pub ai_denoiser: AiDenoiserConfig,
}

impl ChannelDspConfig {
    pub fn default_5band() -> Self {
        Self {
            eq_enabled: true,
            eq_bands: vec![
                EqBandConfig {
                    enabled: true,
                    filter_type: EqFilterType::LowShelf,
                    freq_hz: 80.0,
                    gain_db: 0.0,
                    q: 0.707,
                },
                EqBandConfig {
                    enabled: true,
                    filter_type: EqFilterType::Peak,
                    freq_hz: 250.0,
                    gain_db: 0.0,
                    q: 1.0,
                },
                EqBandConfig {
                    enabled: true,
                    filter_type: EqFilterType::Peak,
                    freq_hz: 1000.0,
                    gain_db: 0.0,
                    q: 1.0,
                },
                EqBandConfig {
                    enabled: true,
                    filter_type: EqFilterType::Peak,
                    freq_hz: 4000.0,
                    gain_db: 0.0,
                    q: 1.0,
                },
                EqBandConfig {
                    enabled: true,
                    filter_type: EqFilterType::HighShelf,
                    freq_hz: 12000.0,
                    gain_db: 0.0,
                    q: 0.707,
                },
            ],
            preamp_db: 0.0,
            auto_preamp: true,
            active_preset: Some("Flat".to_string()),
            mic_monitor: false,
            gate: NoiseGateConfig::default(),
            compressor: CompressorConfig::default(),
            ai_denoiser: AiDenoiserConfig::default(),
        }
    }
}

impl Default for ChannelDspConfig {
    fn default() -> Self {
        Self::default_5band()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VirtualChannel {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    /// Volume in decibels, typically in [-60.0, +12.0].
    pub volume_db: f32,
    pub muted: bool,
    pub target_device: Option<DeviceId>,
    pub dsp: ChannelDspConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioApp {
    pub id: AppStreamId,
    pub name: String,
    pub binary_name: String,
    pub assigned_channel: Option<ChannelId>,
    pub volume: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingRule {
    pub binary_match: String,
    pub channel_id: ChannelId,
}

impl RoutingRule {
    pub fn matches(&self, app: &AudioApp) -> bool {
        let needle = self.binary_match.to_lowercase();
        app.binary_name.to_lowercase().contains(&needle)
            || app.name.to_lowercase().contains(&needle)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub channels: Vec<VirtualChannel>,
    pub routing_rules: Vec<RoutingRule>,
}

pub const SPECTRUM_BANDS: usize = 24;

fn default_spectrum_db() -> [f32; SPECTRUM_BANDS] {
    [-96.0; SPECTRUM_BANDS]
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChannelMeter {
    pub peak_l_db: f32,
    pub peak_r_db: f32,
    pub rms_l_db: f32,
    pub rms_r_db: f32,
    /// 24 logarithmic frequency bands (20 Hz - 20 kHz) in dB for live EQ spectrum display.
    #[serde(default = "default_spectrum_db")]
    pub spectrum_db: [f32; SPECTRUM_BANDS],
}

impl Default for ChannelMeter {
    fn default() -> Self {
        Self {
            peak_l_db: -96.0,
            peak_r_db: -96.0,
            rms_l_db: -96.0,
            rms_r_db: -96.0,
            spectrum_db: default_spectrum_db(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqPresetCategory {
    Reference,
    Gaming,
    Music,
    Cinema,
    Voice,
    Custom,
}

impl EqPresetCategory {
    /// Returns whether built-in presets in this category belong on the given channel kind.
    ///
    /// - `Mic` and `Chat` share a dedicated Voice/Comms EQ set (`Reference` + `Voice` + `Custom`).
    /// - Playback channels (`Game`, `Media`, `Aux`, `Master`) use the Playback EQ set
    ///   (`Reference` + `Gaming` + `Music` + `Cinema` + `Custom`).
    /// - User-created `Custom` channels can access all preset categories.
    pub fn applies_to_channel(self, kind: ChannelKind) -> bool {
        match self {
            EqPresetCategory::Reference | EqPresetCategory::Custom => true,
            EqPresetCategory::Voice => {
                matches!(kind, ChannelKind::Mic | ChannelKind::Chat | ChannelKind::Custom)
            }
            EqPresetCategory::Gaming | EqPresetCategory::Music | EqPresetCategory::Cinema => {
                matches!(
                    kind,
                    ChannelKind::Master
                        | ChannelKind::Game
                        | ChannelKind::Media
                        | ChannelKind::Aux
                        | ChannelKind::Custom
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub category: EqPresetCategory,
    #[serde(default)]
    pub built_in: bool,
    #[serde(default)]
    pub preamp_db: f32,
    pub bands: Vec<EqBandConfig>,
}

impl EqPreset {
    /// Returns whether this preset should be offered for the given channel kind.
    /// User-created and imported presets (`!built_in`) are always available on every channel.
    pub fn applies_to_channel(&self, kind: ChannelKind) -> bool {
        !self.built_in || self.category.applies_to_channel(kind)
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoProfileRule {
    pub binary_match: String,
    pub profile_name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl AutoProfileRule {
    pub fn matches(&self, app: &AudioApp) -> bool {
        if !self.enabled {
            return false;
        }
        let needle = self.binary_match.to_lowercase();
        app.binary_name.to_lowercase().contains(&needle)
            || app.name.to_lowercase().contains(&needle)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppStateSnapshot {
    pub backend_name: String,
    pub active_profile: String,
    pub profile_names: Vec<String>,
    pub devices: Vec<AudioDevice>,
    pub channels: Vec<VirtualChannel>,
    pub apps: Vec<AudioApp>,
    pub routing_rules: Vec<RoutingRule>,
    #[serde(default)]
    pub eq_presets: Vec<EqPreset>,
    #[serde(default = "default_true")]
    pub auto_profile_enabled: bool,
    #[serde(default)]
    pub auto_profile_rules: Vec<AutoProfileRule>,
    #[serde(default)]
    pub can_undo: bool,
    #[serde(default)]
    pub can_redo: bool,
    #[serde(default)]
    pub undo_label: Option<String>,
    #[serde(default)]
    pub redo_label: Option<String>,
}

/// Convert decibels to linear amplitude. Values <= -60 dB are treated as silence (0.0).
pub fn db_to_linear(db: f32) -> f32 {
    if db <= -60.0 {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

/// Convert linear amplitude to decibels, clamped to -96.0 dB floor.
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 1e-5 {
        -96.0
    } else {
        (20.0 * linear.log10()).max(-96.0)
    }
}
