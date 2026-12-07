//! Core domain models, backend abstraction, preset library, config persistence,
//! and generic undo/redo history for `sound-master`.

pub mod backend;
pub mod config;
pub mod history;
pub mod model;
pub mod presets;

pub use backend::{AudioBackend, BackendError, BackendEvent, Result};
pub use config::AppConfig;
pub use history::UndoHistory;
pub use model::*;
pub use presets::{
    built_in_presets, export_autoeq_txt, migrate_legacy_preset_name, parse_autoeq_txt,
    presets_for_channel, EqPresetCategory, PresetError,
};

/// Convenient re-exports for downstream crates and third-party integrations.
pub mod prelude {
    pub use crate::backend::{AudioBackend, BackendError, BackendEvent, Result};
    pub use crate::config::AppConfig;
    pub use crate::history::UndoHistory;
    pub use crate::model::{
        db_to_linear, linear_to_db, AiDenoiserConfig, AppStateSnapshot, AppStreamId, AudioApp,
        AudioDevice, AutoProfileRule, ChannelDspConfig, ChannelId, ChannelKind, ChannelMeter,
        CompressorConfig, DeviceDirection, DeviceId, EqBandConfig, EqFilterType, EqPreset,
        EqPresetCategory, NoiseGateConfig, Profile, RoutingRule, VirtualChannel,
    };
    pub use crate::presets::{
        built_in_presets, export_autoeq_txt, parse_autoeq_txt, presets_for_channel, PresetError,
    };
}
