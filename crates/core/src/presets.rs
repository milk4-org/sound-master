use thiserror::Error;

use crate::model::{ChannelKind, EqBandConfig, EqFilterType, EqPreset};
pub use crate::model::EqPresetCategory;

pub const MAX_EQ_BANDS: usize = 10;

#[derive(Debug, Error)]
pub enum PresetError {
    #[error("no valid EQ filter bands found in preset")]
    EmptyPreset,
    #[error("failed to parse preset: {0}")]
    Parse(String),
}

fn band(filter_type: EqFilterType, freq_hz: f32, gain_db: f32, q: f32) -> EqBandConfig {
    EqBandConfig {
        enabled: true,
        filter_type,
        freq_hz,
        gain_db,
        q,
    }
}

/// Curated built-in parametric EQ presets shipped with Sound Master.
///
/// Organized into two channel-targeted sets plus the universal `Flat` reference:
/// - **Playback channels** (`Game`, `Media`, `Aux`, `Master`):
///   `Flat`, `FPS Footsteps`, `Immersive Gaming`, `Music: Bass & Electronic`,
///   `Music: Acoustic & Vocal`, `Music: Rock & Metal`, `Cinema`, `Late Night`.
/// - **Voice / Comms channels** (`Mic`, `Chat`):
///   `Flat`, `Broadcast`, `Voice Clarity`, `Warm & Deep`, `De-Nasal & Clean`,
///   `Anti-Fatigue Chat`, `Podcast`.
/// - **Custom channels** can access all built-in presets.
pub fn built_in_presets() -> Vec<EqPreset> {
    vec![
        // =====================================================================
        // Universal Reference (all channels)
        // =====================================================================
        EqPreset {
            name: "Flat".to_string(),
            category: EqPresetCategory::Reference,
            built_in: true,
            preamp_db: 0.0,
            bands: vec![
                band(EqFilterType::LowShelf, 80.0, 0.0, 0.707),
                band(EqFilterType::Peak, 250.0, 0.0, 1.0),
                band(EqFilterType::Peak, 1000.0, 0.0, 1.0),
                band(EqFilterType::Peak, 4000.0, 0.0, 1.0),
                band(EqFilterType::HighShelf, 12000.0, 0.0, 0.707),
            ],
        },
        // =====================================================================
        // Playback Set: Gaming (Game, Media, Aux, Master, Custom)
        // =====================================================================
        // Competitive tactical FPS: strips masking explosion/engine rumble and
        // indoor mud while spotlighting 2.5-4 kHz footstep impacts/reloads and
        // 6-7 kHz directional surface cues without fatiguing high-end glare.
        EqPreset {
            name: "FPS Footsteps".to_string(),
            category: EqPresetCategory::Gaming,
            built_in: true,
            preamp_db: -4.5,
            bands: vec![
                band(EqFilterType::LowShelf, 85.0, -4.0, 0.707),
                band(EqFilterType::Peak, 250.0, -2.5, 1.1),
                band(EqFilterType::Peak, 1200.0, 1.0, 1.0),
                band(EqFilterType::Peak, 3200.0, 4.0, 1.3),
                band(EqFilterType::Peak, 6500.0, 2.5, 1.6),
                band(EqFilterType::HighShelf, 12000.0, -1.5, 0.707),
            ],
        },
        // Single-player, RPG & open-world immersion: deep environmental weight,
        // tight low-mids, natural character dialogue, and airy spatial detail.
        EqPreset {
            name: "Immersive Gaming".to_string(),
            category: EqPresetCategory::Gaming,
            built_in: true,
            preamp_db: -3.2,
            bands: vec![
                band(EqFilterType::LowShelf, 70.0, 3.0, 0.707),
                band(EqFilterType::Peak, 260.0, -1.5, 1.2),
                band(EqFilterType::Peak, 1000.0, 0.5, 1.0),
                band(EqFilterType::Peak, 2800.0, 1.5, 1.2),
                band(EqFilterType::Peak, 6000.0, 1.5, 1.4),
                band(EqFilterType::HighShelf, 11500.0, 2.0, 0.707),
            ],
        },
        // =====================================================================
        // Playback Set: Music (3 distinct genre curves)
        // =====================================================================
        // EDM, Hip-Hop, House, Drum & Bass, Synthwave: deep sub-bass/808
        // foundation, punchy kick thump, scooped mud, and crisp digital sheen.
        EqPreset {
            name: "Music: Bass & Electronic".to_string(),
            category: EqPresetCategory::Music,
            built_in: true,
            preamp_db: -4.5,
            bands: vec![
                band(EqFilterType::LowShelf, 60.0, 4.5, 0.707),
                band(EqFilterType::Peak, 125.0, 2.0, 1.2),
                band(EqFilterType::Peak, 350.0, -2.0, 1.3),
                band(EqFilterType::Peak, 1800.0, 1.0, 1.1),
                band(EqFilterType::Peak, 5500.0, 1.0, 1.4),
                band(EqFilterType::HighShelf, 11000.0, 2.5, 0.707),
            ],
        },
        // Acoustic, Folk, Jazz, Classical, Indie & Vocals: organic warmth,
        // clean room-box cut, intimate vocal/string presence, smooth sibilance,
        // and natural top-end air.
        EqPreset {
            name: "Music: Acoustic & Vocal".to_string(),
            category: EqPresetCategory::Music,
            built_in: true,
            preamp_db: -2.6,
            bands: vec![
                band(EqFilterType::LowShelf, 80.0, 1.0, 0.707),
                band(EqFilterType::Peak, 280.0, -1.5, 1.3),
                band(EqFilterType::Peak, 1600.0, 1.5, 1.1),
                band(EqFilterType::Peak, 3500.0, 2.0, 1.3),
                band(EqFilterType::Peak, 6000.0, -0.5, 2.0),
                band(EqFilterType::HighShelf, 10500.0, 2.0, 0.707),
            ],
        },
        // Rock, Metal, Punk & Alternative: tight kick/bass weight, snare body,
        // scooped distorted guitar mud at 400 Hz, assertive midrange crunch
        // without 3.5 kHz ear fatigue, and energetic cymbal shimmer.
        EqPreset {
            name: "Music: Rock & Metal".to_string(),
            category: EqPresetCategory::Music,
            built_in: true,
            preamp_db: -3.2,
            bands: vec![
                band(EqFilterType::LowShelf, 75.0, 3.0, 0.707),
                band(EqFilterType::Peak, 150.0, 1.5, 1.2),
                band(EqFilterType::Peak, 400.0, -2.5, 1.4),
                band(EqFilterType::Peak, 1600.0, 1.0, 1.1),
                band(EqFilterType::Peak, 3500.0, 2.0, 1.4),
                band(EqFilterType::HighShelf, 10000.0, 2.0, 0.707),
            ],
        },
        // =====================================================================
        // Playback Set: Cinema & Low-Volume
        // =====================================================================
        // Movies, TV & Anime: theatrical LFE depth without muddy explosions,
        // elevated dialogue intelligibility (1.8-3.8 kHz), tamed harshness,
        // and spacious atmosphere.
        EqPreset {
            name: "Cinema".to_string(),
            category: EqPresetCategory::Cinema,
            built_in: true,
            preamp_db: -3.6,
            bands: vec![
                band(EqFilterType::LowShelf, 65.0, 3.5, 0.707),
                band(EqFilterType::Peak, 280.0, -2.0, 1.2),
                band(EqFilterType::Peak, 1800.0, 2.5, 1.2),
                band(EqFilterType::Peak, 3800.0, 1.5, 1.4),
                band(EqFilterType::Peak, 7000.0, -1.0, 1.8),
                band(EqFilterType::HighShelf, 12000.0, 1.5, 0.707),
            ],
        },
        // Low-volume night listening: rolls off sub-rumble, tames explosive
        // low-end spikes, lifts speech/midrange clarity for quiet volumes, and
        // softens piercing highs.
        EqPreset {
            name: "Late Night".to_string(),
            category: EqPresetCategory::Cinema,
            built_in: true,
            preamp_db: -3.2,
            bands: vec![
                band(EqFilterType::HighPass, 45.0, 0.0, 0.707),
                band(EqFilterType::LowShelf, 100.0, -2.5, 0.707),
                band(EqFilterType::Peak, 1500.0, 2.0, 1.0),
                band(EqFilterType::Peak, 3200.0, 2.5, 1.2),
                band(EqFilterType::HighShelf, 9000.0, -2.0, 0.707),
            ],
        },
        // =====================================================================
        // Voice / Comms Set (Mic, Chat, Custom)
        // =====================================================================
        // Studio radio / streamer voice: cleans sub-rumble, adds rich chest
        // warmth, carves proximity mud, lifts authoritative presence, gently
        // de-esses sibilance, and adds condenser air.
        EqPreset {
            name: "Broadcast".to_string(),
            category: EqPresetCategory::Voice,
            built_in: true,
            preamp_db: -2.8,
            bands: vec![
                band(EqFilterType::HighPass, 80.0, 0.0, 0.707),
                band(EqFilterType::Peak, 135.0, 2.5, 1.1),
                band(EqFilterType::Peak, 350.0, -3.0, 1.4),
                band(EqFilterType::Peak, 2800.0, 2.5, 1.3),
                band(EqFilterType::Peak, 6500.0, -1.5, 2.5),
                band(EqFilterType::HighShelf, 11000.0, 2.0, 0.707),
            ],
        },
        // High-intelligibility comms: strips rumble and muffled low-mids,
        // focuses on 1.5-3.2 kHz consonant definition so callouts cut cleanly
        // through loud games or noisy rooms without bright-headset glare.
        EqPreset {
            name: "Voice Clarity".to_string(),
            category: EqPresetCategory::Voice,
            built_in: true,
            preamp_db: -3.4,
            bands: vec![
                band(EqFilterType::HighPass, 100.0, 0.0, 0.707),
                band(EqFilterType::Peak, 280.0, -3.0, 1.3),
                band(EqFilterType::Peak, 1500.0, 1.5, 1.1),
                band(EqFilterType::Peak, 3200.0, 3.0, 1.4),
                band(EqFilterType::Peak, 6800.0, -1.5, 2.2),
                band(EqFilterType::HighShelf, 10000.0, 1.0, 0.707),
            ],
        },
        // Full-bodied, smooth baritone tone: adds chest depth to thin headset
        // mics or harsh teammates while cutting boxiness and brittle highs.
        EqPreset {
            name: "Warm & Deep".to_string(),
            category: EqPresetCategory::Voice,
            built_in: true,
            preamp_db: -2.8,
            bands: vec![
                band(EqFilterType::HighPass, 70.0, 0.0, 0.707),
                band(EqFilterType::Peak, 130.0, 3.0, 1.1),
                band(EqFilterType::Peak, 380.0, -2.5, 1.4),
                band(EqFilterType::Peak, 2500.0, 1.5, 1.2),
                band(EqFilterType::HighShelf, 7500.0, -1.5, 0.707),
            ],
        },
        // Corrective voice curve for nasal/honky mics and untreated rooms:
        // targets 250 Hz boxiness and 900 Hz nasal resonance, then restores
        // open, natural presence.
        EqPreset {
            name: "De-Nasal & Clean".to_string(),
            category: EqPresetCategory::Voice,
            built_in: true,
            preamp_db: -2.2,
            bands: vec![
                band(EqFilterType::HighPass, 85.0, 0.0, 0.707),
                band(EqFilterType::Peak, 250.0, -2.5, 1.3),
                band(EqFilterType::Peak, 900.0, -3.5, 1.8),
                band(EqFilterType::Peak, 3000.0, 2.0, 1.3),
                band(EqFilterType::HighShelf, 10000.0, 1.5, 0.707),
            ],
        },
        // Long-session ear comfort for Discord/Zoom/Teams: removes mic bumps
        // and mud, keeps speech effortless at 2.2 kHz, and aggressively tames
        // 5.5 kHz+ sibilance and cheap-headset harshness.
        EqPreset {
            name: "Anti-Fatigue Chat".to_string(),
            category: EqPresetCategory::Voice,
            built_in: true,
            preamp_db: -1.6,
            bands: vec![
                band(EqFilterType::HighPass, 95.0, 0.0, 0.707),
                band(EqFilterType::Peak, 300.0, -2.0, 1.3),
                band(EqFilterType::Peak, 2200.0, 1.5, 1.1),
                band(EqFilterType::Peak, 5500.0, -3.0, 1.6),
                band(EqFilterType::HighShelf, 8500.0, -2.5, 0.707),
            ],
        },
        // Balanced, natural spoken-word curve for podcasts, meetings, and
        // voiceovers: subtle warmth, clean low-mid cut, and gentle clarity.
        EqPreset {
            name: "Podcast".to_string(),
            category: EqPresetCategory::Voice,
            built_in: true,
            preamp_db: -2.2,
            bands: vec![
                band(EqFilterType::HighPass, 75.0, 0.0, 0.707),
                band(EqFilterType::Peak, 160.0, 1.5, 1.1),
                band(EqFilterType::Peak, 400.0, -2.5, 1.5),
                band(EqFilterType::Peak, 3000.0, 2.0, 1.3),
                band(EqFilterType::HighShelf, 10000.0, 1.5, 0.707),
            ],
        },
    ]
}

/// Returns the built-in EQ presets tailored for a specific virtual channel kind.
pub fn presets_for_channel(kind: ChannelKind) -> Vec<EqPreset> {
    built_in_presets()
        .into_iter()
        .filter(|p| p.applies_to_channel(kind))
        .collect()
}

/// Maps renamed legacy built-in preset names to their current canonical names.
pub fn migrate_legacy_preset_name(name: &str) -> Option<&'static str> {
    match name {
        "Broadcast Mic" => Some("Broadcast"),
        "Podcast Voice" => Some("Podcast"),
        _ => None,
    }
}

/// Parse an Equalizer APO / AutoEQ `.txt` preset into an `EqPreset`.
///
/// Supported lines:
/// - `Preamp: -4.2 dB`
/// - `Filter 1: ON PK Fc 105 Hz Gain 3.2 dB Q 0.70`
///   Filter types: `PK`/`PEQ` (Peak), `LS`/`LSC` (LowShelf), `HS`/`HSC` (HighShelf),
///   `HP`/`HPQ` (HighPass), `LP`/`LPQ` (LowPass).
pub fn parse_autoeq_txt(input: &str, name: String) -> Result<EqPreset, PresetError> {
    let mut preamp_db = 0.0_f32;
    let mut bands = Vec::new();

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some(rest) = line.strip_prefix("Preamp:") {
            let val_str = rest.trim().trim_end_matches("dB").trim();
            if let Ok(val) = val_str.parse::<f32>() {
                preamp_db = val.clamp(-24.0, 12.0);
            }
            continue;
        }

        if line.starts_with("Filter") {
            let Some((_, after_colon)) = line.split_once(':') else {
                continue;
            };
            let tokens: Vec<&str> = after_colon.split_whitespace().collect();
            if tokens.len() < 4 {
                continue;
            }

            let enabled = tokens[0].eq_ignore_ascii_case("ON");
            let filter_type = match tokens[1].to_ascii_uppercase().as_str() {
                "PK" | "PEQ" => EqFilterType::Peak,
                "LS" | "LSC" => EqFilterType::LowShelf,
                "HS" | "HSC" => EqFilterType::HighShelf,
                "HP" | "HPQ" => EqFilterType::HighPass,
                "LP" | "LPQ" => EqFilterType::LowPass,
                _ => continue,
            };

            let mut freq_hz = None;
            let mut gain_db = 0.0_f32;
            let mut q = 0.707_f32;

            let mut i = 2;
            while i + 1 < tokens.len() {
                match tokens[i].to_ascii_lowercase().as_str() {
                    "fc" => {
                        if let Ok(v) = tokens[i + 1].parse::<f32>() {
                            freq_hz = Some(v.clamp(20.0, 20_000.0));
                        }
                        i += 2;
                    }
                    "gain" => {
                        if let Ok(v) = tokens[i + 1].parse::<f32>() {
                            gain_db = v.clamp(-15.0, 15.0);
                        }
                        i += 2;
                    }
                    "q" => {
                        if let Ok(v) = tokens[i + 1].parse::<f32>() {
                            q = v.clamp(0.1, 18.0);
                        }
                        i += 2;
                    }
                    _ => i += 1,
                }
            }

            if let Some(freq) = freq_hz {
                bands.push(EqBandConfig {
                    enabled,
                    filter_type,
                    freq_hz: freq,
                    gain_db,
                    q,
                });
                if bands.len() >= MAX_EQ_BANDS {
                    break;
                }
            }
        }
    }

    if bands.is_empty() {
        return Err(PresetError::EmptyPreset);
    }

    Ok(EqPreset {
        name: if name.trim().is_empty() {
            "Imported Preset".to_string()
        } else {
            name.trim().to_string()
        },
        category: EqPresetCategory::Custom,
        built_in: false,
        preamp_db,
        bands,
    })
}

/// Export an `EqPreset` to standard Equalizer APO / AutoEQ `.txt` format.
pub fn export_autoeq_txt(preset: &EqPreset) -> String {
    let mut out = String::new();
    out.push_str(&format!("# Sound Master EQ Preset: {}\n", preset.name));
    out.push_str(&format!("Preamp: {:.1} dB\n", preset.preamp_db));

    for (idx, b) in preset.bands.iter().enumerate() {
        let state = if b.enabled { "ON" } else { "OFF" };
        let ftype = match b.filter_type {
            EqFilterType::Peak => "PK",
            EqFilterType::LowShelf => "LSC",
            EqFilterType::HighShelf => "HSC",
            EqFilterType::HighPass => "HPQ",
            EqFilterType::LowPass => "LPQ",
        };
        out.push_str(&format!(
            "Filter {}: {} {} Fc {:.0} Hz Gain {:.1} dB Q {:.2}\n",
            idx + 1,
            state,
            ftype,
            b.freq_hz,
            b.gain_db,
            b.q
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_presets_are_non_empty() {
        let presets = built_in_presets();
        assert!(presets.len() >= 5);
        assert!(presets.iter().all(|p| !p.bands.is_empty() && p.built_in));
    }

    #[test]
    fn autoeq_txt_parse_and_export_roundtrip() {
        let sample = "\
Preamp: -5.4 dB
Filter 1: ON LSC Fc 105 Hz Gain 3.5 dB Q 0.70
Filter 2: ON PK Fc 2500 Hz Gain -2.0 dB Q 1.80
Filter 3: OFF HSC Fc 10000 Hz Gain 1.5 dB Q 0.71
";
        let preset = parse_autoeq_txt(sample, "HD600 AutoEQ".into()).expect("parse");
        assert_eq!(preset.name, "HD600 AutoEQ");
        assert!((preset.preamp_db - (-5.4)).abs() < 0.01);
        assert_eq!(preset.bands.len(), 3);
        assert_eq!(preset.bands[0].filter_type, EqFilterType::LowShelf);
        assert!(!preset.bands[2].enabled);

        let exported = export_autoeq_txt(&preset);
        let reparsed = parse_autoeq_txt(&exported, "HD600 AutoEQ".into()).expect("reparse");
        assert_eq!(reparsed.bands.len(), 3);
        assert!((reparsed.bands[1].gain_db - (-2.0)).abs() < 0.05);
    }

    #[test]
    fn empty_or_garbage_autoeq_returns_error() {
        let err = parse_autoeq_txt("not a valid preset file\nhello world", "Bad".into());
        assert!(matches!(err, Err(PresetError::EmptyPreset)));
    }

    #[test]
    fn built_in_presets_have_unique_names_and_valid_bands() {
        let presets = built_in_presets();
        let mut names = std::collections::HashSet::new();
        for p in &presets {
            assert!(
                names.insert(p.name.as_str()),
                "duplicate built-in preset name: {}",
                p.name
            );
            assert!(
                !p.bands.is_empty() && p.bands.len() <= MAX_EQ_BANDS,
                "preset '{}' has invalid band count {}",
                p.name,
                p.bands.len()
            );
            for b in &p.bands {
                assert!(
                    (20.0..=20_000.0).contains(&b.freq_hz),
                    "preset '{}' has out-of-range freq {}",
                    p.name,
                    b.freq_hz
                );
                assert!(
                    (-15.0..=15.0).contains(&b.gain_db),
                    "preset '{}' has out-of-range gain {}",
                    p.name,
                    b.gain_db
                );
                assert!(
                    (0.1..=18.0).contains(&b.q),
                    "preset '{}' has out-of-range Q {}",
                    p.name,
                    b.q
                );
            }
        }
    }

    #[test]
    fn mic_and_chat_use_dedicated_voice_set_without_cinema_gaming_or_music() {
        let mic = presets_for_channel(ChannelKind::Mic);
        let chat = presets_for_channel(ChannelKind::Chat);
        assert_eq!(mic, chat);

        let names: Vec<&str> = mic.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"Flat"));
        assert!(names.contains(&"Broadcast"));
        assert!(names.contains(&"Voice Clarity"));
        assert!(names.contains(&"Warm & Deep"));
        assert!(names.contains(&"De-Nasal & Clean"));
        assert!(names.contains(&"Anti-Fatigue Chat"));
        assert!(names.contains(&"Podcast"));

        assert!(
            mic.iter().all(|p| matches!(
                p.category,
                EqPresetCategory::Reference | EqPresetCategory::Voice
            )),
            "Mic/Chat should only contain Reference and Voice built-in presets"
        );
        assert!(!names.contains(&"Cinema"));
        assert!(!names.contains(&"FPS Footsteps"));
        assert!(!names.contains(&"Music: Rock & Metal"));
    }

    #[test]
    fn playback_channels_exclude_voice_presets_and_include_three_music_genres() {
        for kind in [
            ChannelKind::Master,
            ChannelKind::Game,
            ChannelKind::Media,
            ChannelKind::Aux,
        ] {
            let presets = presets_for_channel(kind);
            let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
            assert!(names.contains(&"Flat"));
            assert!(names.contains(&"FPS Footsteps"));
            assert!(names.contains(&"Immersive Gaming"));
            assert!(names.contains(&"Cinema"));
            assert!(names.contains(&"Late Night"));
            assert!(
                presets
                    .iter()
                    .filter(|p| p.category == EqPresetCategory::Music)
                    .count()
                    == 3,
                "expected 3 distinct music genre presets on {kind:?}"
            );
            assert!(
                presets.iter().all(|p| p.category != EqPresetCategory::Voice),
                "playback channel {kind:?} should not include Voice presets"
            );
        }
    }

    #[test]
    fn custom_channel_and_user_presets_are_unrestricted() {
        assert_eq!(
            presets_for_channel(ChannelKind::Custom).len(),
            built_in_presets().len()
        );

        let user_preset = EqPreset {
            name: "My Custom".to_string(),
            category: EqPresetCategory::Custom,
            built_in: false,
            preamp_db: 0.0,
            bands: vec![band(EqFilterType::Peak, 1000.0, 2.0, 1.0)],
        };
        for kind in [
            ChannelKind::Master,
            ChannelKind::Game,
            ChannelKind::Chat,
            ChannelKind::Media,
            ChannelKind::Aux,
            ChannelKind::Mic,
            ChannelKind::Custom,
        ] {
            assert!(user_preset.applies_to_channel(kind));
        }
    }
}
