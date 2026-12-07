use sound_master_core::EqBandConfig;

use crate::biquad::Biquad;
use crate::AudioProcessor;

/// Stereo parametric equalizer with configurable biquad bands.
#[derive(Debug, Clone)]
pub struct ParametricEq {
    sample_rate: f32,
    enabled: bool,
    bands_l: Vec<Biquad>,
    bands_r: Vec<Biquad>,
    band_enabled: Vec<bool>,
}

impl ParametricEq {
    pub fn new(sample_rate: f32, bands: &[EqBandConfig]) -> Self {
        let mut eq = Self {
            sample_rate,
            enabled: true,
            bands_l: Vec::with_capacity(bands.len()),
            bands_r: Vec::with_capacity(bands.len()),
            band_enabled: Vec::with_capacity(bands.len()),
        };
        eq.configure(true, bands);
        eq
    }

    pub fn configure(&mut self, enabled: bool, bands: &[EqBandConfig]) {
        self.enabled = enabled;
        self.bands_l.resize(bands.len(), Biquad::bypass());
        self.bands_r.resize(bands.len(), Biquad::bypass());
        self.band_enabled.resize(bands.len(), false);

        for (i, cfg) in bands.iter().enumerate() {
            self.band_enabled[i] = cfg.enabled;
            self.bands_l[i].update(
                cfg.filter_type,
                self.sample_rate,
                cfg.freq_hz,
                cfg.gain_db,
                cfg.q,
            );
            self.bands_r[i].update(
                cfg.filter_type,
                self.sample_rate,
                cfg.freq_hz,
                cfg.gain_db,
                cfg.q,
            );
        }
    }

    /// Compute combined EQ magnitude response in dB at `freq_hz` (including `preamp_db`).
    pub fn response_db(
        bands: &[EqBandConfig],
        preamp_db: f32,
        sample_rate: f32,
        freq_hz: f32,
    ) -> f32 {
        let mut total_db = preamp_db;
        for cfg in bands {
            if cfg.enabled {
                let b = Biquad::design(
                    cfg.filter_type,
                    sample_rate,
                    cfg.freq_hz,
                    cfg.gain_db,
                    cfg.q,
                );
                total_db += b.magnitude_db(freq_hz, sample_rate);
            }
        }
        total_db
    }

    /// Estimate peak positive boost across the audible spectrum (20 Hz - 20 kHz) without preamp.
    pub fn max_boost_db(bands: &[EqBandConfig], sample_rate: f32) -> f32 {
        let filters: Vec<Biquad> = bands
            .iter()
            .filter(|b| b.enabled)
            .map(|b| Biquad::design(b.filter_type, sample_rate, b.freq_hz, b.gain_db, b.q))
            .collect();
        if filters.is_empty() {
            return 0.0;
        }
        let steps = 96;
        let log_min = 20.0_f32.ln();
        let log_max = 20_000.0_f32.ln();
        let mut max_db = 0.0_f32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let f = (log_min + t * (log_max - log_min)).exp();
            let sum: f32 = filters.iter().map(|b| b.magnitude_db(f, sample_rate)).sum();
            max_db = max_db.max(sum);
        }
        max_db
    }
}

impl AudioProcessor for ParametricEq {
    fn process(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        // Interleaved stereo: [L, R, L, R, ...]
        for frame in samples.as_chunks_mut::<2>().0 {
            let mut l = frame[0];
            let mut r = frame[1];
            for i in 0..self.bands_l.len() {
                if self.band_enabled[i] {
                    l = self.bands_l[i].process_sample(l);
                    r = self.bands_r[i].process_sample(r);
                }
            }
            frame[0] = l;
            frame[1] = r;
        }
    }

    fn reset(&mut self) {
        for b in &mut self.bands_l {
            b.reset();
        }
        for b in &mut self.bands_r {
            b.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sound_master_core::EqFilterType;
    use std::f32::consts::PI;

    #[test]
    fn peak_boost_increases_target_frequency_energy() {
        let sr = 48_000.0;
        let band = EqBandConfig {
            enabled: true,
            filter_type: EqFilterType::Peak,
            freq_hz: 1000.0,
            gain_db: 12.0,
            q: 1.0,
        };
        let mut eq = ParametricEq::new(sr, &[band]);

        let frames = 2048;
        let mut buf = vec![0.0_f32; frames * 2];
        for i in 0..frames {
            let s = (2.0 * PI * 1000.0 * i as f32 / sr).sin() * 0.1;
            buf[i * 2] = s;
            buf[i * 2 + 1] = s;
        }
        let orig_rms: f32 = (buf.iter().map(|v| v * v).sum::<f32>() / buf.len() as f32).sqrt();
        eq.process(&mut buf);
        let out_rms: f32 = (buf.iter().map(|v| v * v).sum::<f32>() / buf.len() as f32).sqrt();

        assert!(out_rms > orig_rms * 2.5, "expected +12dB boost, got {out_rms} vs {orig_rms}");
    }

    #[test]
    fn all_built_in_presets_have_safe_preamp_headroom() {
        for sr in [44_100.0_f32, 48_000.0_f32] {
            for preset in sound_master_core::built_in_presets() {
                let max_boost = ParametricEq::max_boost_db(&preset.bands, sr);
                let net_peak = max_boost + preset.preamp_db;
                assert!(
                    net_peak <= 0.05,
                    "preset '{}' clips at {sr} Hz without auto-preamp: max_boost={max_boost:.2} dB, preamp={:.2} dB, net={net_peak:.2} dB",
                    preset.name,
                    preset.preamp_db
                );
                assert!(
                    net_peak >= -0.8,
                    "preset '{}' preamp is overly attenuated at {sr} Hz: max_boost={max_boost:.2} dB, preamp={:.2} dB, net={net_peak:.2} dB",
                    preset.name,
                    preset.preamp_db
                );
            }
        }
    }

    #[test]
    fn built_in_presets_match_acoustic_targets() {
        let sr = 48_000.0;
        let presets = sound_master_core::built_in_presets();
        let find = |name: &str| {
            presets
                .iter()
                .find(|p| p.name == name)
                .unwrap_or_else(|| panic!("missing preset '{name}'"))
        };

        // Flat: 0 dB across the spectrum
        let flat = find("Flat");
        for f in [40.0, 250.0, 1000.0, 4000.0, 12000.0] {
            let db = ParametricEq::response_db(&flat.bands, 0.0, sr, f);
            assert!(db.abs() < 0.01, "Flat at {f} Hz should be 0 dB, got {db}");
        }

        // FPS Footsteps: cuts sub-bass rumble, boosts 3.2 kHz footstep zone
        let fps = find("FPS Footsteps");
        assert!(ParametricEq::response_db(&fps.bands, 0.0, sr, 50.0) < -3.0);
        assert!(ParametricEq::response_db(&fps.bands, 0.0, sr, 3200.0) > 3.0);

        // Music: Rock & Metal: punchy low end, scooped 400 Hz mud, controlled non-harsh 3.5 kHz
        let rock = find("Music: Rock & Metal");
        assert!(ParametricEq::response_db(&rock.bands, 0.0, sr, 50.0) > 2.0);
        assert!(ParametricEq::response_db(&rock.bands, 0.0, sr, 400.0) < -1.5);
        let rock_3k5 = ParametricEq::response_db(&rock.bands, 0.0, sr, 3500.0);
        assert!(
            (1.5..=3.0).contains(&rock_3k5),
            "Music: Rock & Metal at 3.5 kHz should be energetic without harsh glare, got {rock_3k5:.2} dB"
        );

        // Voice Clarity: high-passes rumble, cuts 280 Hz mud, boosts 3.2 kHz presence
        let clarity = find("Voice Clarity");
        assert!(ParametricEq::response_db(&clarity.bands, 0.0, sr, 40.0) < -10.0);
        assert!(ParametricEq::response_db(&clarity.bands, 0.0, sr, 280.0) < -2.0);
        assert!(ParametricEq::response_db(&clarity.bands, 0.0, sr, 3200.0) > 2.5);

        // Anti-Fatigue Chat: attenuates harsh 5.5 kHz+ sibilance and top end
        let anti_fatigue = find("Anti-Fatigue Chat");
        assert!(ParametricEq::response_db(&anti_fatigue.bands, 0.0, sr, 2200.0) > 0.5);
        assert!(ParametricEq::response_db(&anti_fatigue.bands, 0.0, sr, 5500.0) < -2.5);
        assert!(ParametricEq::response_db(&anti_fatigue.bands, 0.0, sr, 12000.0) < -2.0);

        // De-Nasal & Clean: cuts 900 Hz nasal resonance
        let de_nasal = find("De-Nasal & Clean");
        assert!(ParametricEq::response_db(&de_nasal.bands, 0.0, sr, 900.0) < -2.5);

        // Warm & Deep: boosts 130 Hz chest warmth while dipping 380 Hz boxiness
        let warm = find("Warm & Deep");
        assert!(ParametricEq::response_db(&warm.bands, 0.0, sr, 130.0) > 2.0);
        assert!(ParametricEq::response_db(&warm.bands, 0.0, sr, 380.0) < -1.5);
    }
}
