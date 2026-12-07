use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{
    AutoProfileRule, ChannelDspConfig, ChannelId, ChannelKind, EqPreset, Profile, RoutingRule,
    VirtualChannel,
};
use crate::presets::built_in_presets;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("toml parse error: {0}")]
    Deserialize(#[from] toml::de::Error),
    #[error("toml serialize error: {0}")]
    Serialize(#[from] toml::ser::Error),
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub active_profile: String,
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub eq_presets: Vec<EqPreset>,
    #[serde(default = "default_true")]
    pub auto_profile_enabled: bool,
    #[serde(default)]
    pub auto_profile_rules: Vec<AutoProfileRule>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_profile = Profile {
            name: "Default".to_string(),
            channels: default_sonar_channels(),
            routing_rules: vec![
                RoutingRule {
                    binary_match: "discord".to_string(),
                    channel_id: ChannelId::new("chat"),
                },
                RoutingRule {
                    binary_match: "firefox".to_string(),
                    channel_id: ChannelId::new("media"),
                },
                RoutingRule {
                    binary_match: "spotify".to_string(),
                    channel_id: ChannelId::new("media"),
                },
            ],
        };

        Self {
            active_profile: default_profile.name.clone(),
            profiles: vec![default_profile],
            eq_presets: Vec::new(),
            auto_profile_enabled: true,
            auto_profile_rules: Vec::new(),
        }
    }
}

fn dsp_from_preset(preset_name: &str) -> ChannelDspConfig {
    let mut dsp = ChannelDspConfig::default_5band();
    if let Some(p) = built_in_presets().into_iter().find(|p| p.name == preset_name) {
        dsp.eq_enabled = true;
        dsp.eq_bands = p.bands;
        dsp.preamp_db = p.preamp_db;
        dsp.active_preset = Some(p.name);
    }
    dsp
}

pub fn default_sonar_channels() -> Vec<VirtualChannel> {
    vec![
        VirtualChannel {
            id: ChannelId::new("game"),
            name: "Game".to_string(),
            kind: ChannelKind::Game,
            volume_db: 0.0,
            muted: false,
            target_device: None,
            dsp: dsp_from_preset("Immersive Gaming"),
        },
        VirtualChannel {
            id: ChannelId::new("chat"),
            name: "Chat".to_string(),
            kind: ChannelKind::Chat,
            volume_db: 0.0,
            muted: false,
            target_device: None,
            dsp: dsp_from_preset("Voice Clarity"),
        },
        VirtualChannel {
            id: ChannelId::new("media"),
            name: "Media".to_string(),
            kind: ChannelKind::Media,
            volume_db: 0.0,
            muted: false,
            target_device: None,
            dsp: dsp_from_preset("Music: Acoustic & Vocal"),
        },
        VirtualChannel {
            id: ChannelId::new("aux"),
            name: "Aux".to_string(),
            kind: ChannelKind::Aux,
            volume_db: 0.0,
            muted: false,
            target_device: None,
            dsp: dsp_from_preset("Flat"),
        },
        VirtualChannel {
            id: ChannelId::new("mic"),
            name: "Mic".to_string(),
            kind: ChannelKind::Mic,
            volume_db: 0.0,
            muted: false,
            target_device: None,
            dsp: {
                let mut dsp = dsp_from_preset("Broadcast");
                dsp.gate.enabled = true;
                dsp.compressor.enabled = true;
                dsp
            },
        },
    ]
}

impl AppConfig {
    pub fn default_path() -> PathBuf {
        if let Some(dirs) = ProjectDirs::from("io", "sound-master", "sound-master") {
            dirs.config_dir().join("config.toml")
        } else {
            PathBuf::from("sound-master.toml")
        }
    }

    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            let cfg = Self::default();
            cfg.save(path)?;
            return Ok(cfg);
        }
        let raw = fs::read_to_string(path)?;
        let mut cfg: Self = toml::from_str(&raw)?;
        cfg.migrate_legacy_presets();
        Ok(cfg)
    }

    /// Updates any saved channel `active_preset` references that still point to
    /// renamed legacy built-in preset names.
    pub fn migrate_legacy_presets(&mut self) {
        for profile in &mut self.profiles {
            for ch in &mut profile.channels {
                if let Some(current) = ch.dsp.active_preset.as_deref()
                    && let Some(renamed) = crate::presets::migrate_legacy_preset_name(current)
                {
                    ch.dsp.active_preset = Some(renamed.to_string());
                }
            }
        }
    }

    /// Atomically persist configuration via a temporary sibling file + rename.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let raw = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        fs::write(&tmp_path, raw)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }

    pub fn active_profile(&self) -> Option<&Profile> {
        self.profiles
            .iter()
            .find(|p| p.name == self.active_profile)
            .or_else(|| self.profiles.first())
    }

    pub fn active_profile_mut(&mut self) -> Option<&mut Profile> {
        let idx = self
            .profiles
            .iter()
            .position(|p| p.name == self.active_profile)
            .or_else(|| (!self.profiles.is_empty()).then_some(0))?;
        Some(&mut self.profiles[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppStreamId, AudioApp};

    #[test]
    fn default_config_roundtrip() {
        let cfg = AppConfig::default();
        let serialized = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: AppConfig = toml::from_str(&serialized).expect("deserialize");
        assert_eq!(cfg, parsed);
        assert_eq!(parsed.active_profile().unwrap().channels.len(), 5);
    }

    #[test]
    fn routing_rule_matches_case_insensitive() {
        let rule = RoutingRule {
            binary_match: "Discord".to_string(),
            channel_id: ChannelId::new("chat"),
        };
        let app = AudioApp {
            id: AppStreamId::new("1"),
            name: "Discord Voice".to_string(),
            binary_name: "discord".to_string(),
            assigned_channel: None,
            volume: 1.0,
            muted: false,
        };
        assert!(rule.matches(&app));
    }

    #[test]
    fn migrates_legacy_built_in_preset_names() {
        let mut cfg = AppConfig::default();
        let channels = &mut cfg.profiles[0].channels;
        channels[1].dsp.active_preset = Some("Podcast Voice".to_string());
        channels[4].dsp.active_preset = Some("Broadcast Mic".to_string());

        cfg.migrate_legacy_presets();

        assert_eq!(
            cfg.profiles[0].channels[1].dsp.active_preset.as_deref(),
            Some("Podcast")
        );
        assert_eq!(
            cfg.profiles[0].channels[4].dsp.active_preset.as_deref(),
            Some("Broadcast")
        );
    }
}
