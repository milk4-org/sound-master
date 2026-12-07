use sound_master_core::{
    db_to_linear, linear_to_db, ChannelMeter, CompressorConfig, NoiseGateConfig,
};

use crate::AudioProcessor;

/// Smooth stereo noise gate with precomputed attack, hold, and release coefficients.
#[derive(Debug, Clone)]
pub struct NoiseGate {
    sample_rate: f32,
    cfg: NoiseGateConfig,
    threshold_lin: f32,
    attack_coeff: f32,
    release_coeff: f32,
    hold_samples: u32,
    gain: f32,
    hold_counter: u32,
}

impl NoiseGate {
    pub fn new(sample_rate: f32, cfg: NoiseGateConfig) -> Self {
        let mut gate = Self {
            sample_rate,
            cfg: cfg.clone(),
            threshold_lin: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            hold_samples: 0,
            gain: 0.0,
            hold_counter: 0,
        };
        gate.configure(cfg);
        gate
    }

    pub fn configure(&mut self, cfg: NoiseGateConfig) {
        self.threshold_lin = db_to_linear(cfg.threshold_db);
        self.attack_coeff = (-1.0 / (cfg.attack_ms.max(0.1) * 0.001 * self.sample_rate)).exp();
        self.release_coeff = (-1.0 / (cfg.release_ms.max(1.0) * 0.001 * self.sample_rate)).exp();
        self.hold_samples = (cfg.hold_ms.max(0.0) * 0.001 * self.sample_rate) as u32;
        self.cfg = cfg;
    }
}

impl AudioProcessor for NoiseGate {
    #[inline]
    fn process(&mut self, samples: &mut [f32]) {
        if !self.cfg.enabled {
            return;
        }
        let threshold_lin = self.threshold_lin;
        let attack_coeff = self.attack_coeff;
        let release_coeff = self.release_coeff;
        let hold_samples = self.hold_samples;

        for frame in samples.as_chunks_mut::<2>().0 {
            let level = frame[0].abs().max(frame[1].abs());
            let target_gain = if level >= threshold_lin {
                self.hold_counter = hold_samples;
                1.0
            } else if self.hold_counter > 0 {
                self.hold_counter -= 1;
                1.0
            } else {
                0.0
            };

            let coeff = if target_gain > self.gain {
                attack_coeff
            } else {
                release_coeff
            };
            self.gain = coeff * self.gain + (1.0 - coeff) * target_gain;

            frame[0] *= self.gain;
            frame[1] *= self.gain;
        }
    }

    fn reset(&mut self) {
        self.gain = 0.0;
        self.hold_counter = 0;
    }
}

/// Stereo feed-forward peak compressor with precomputed coefficients and makeup gain.
#[derive(Debug, Clone)]
pub struct Compressor {
    sample_rate: f32,
    cfg: CompressorConfig,
    attack_coeff: f32,
    release_coeff: f32,
    slope: f32,
    makeup_lin: f32,
    envelope_db: f32,
}

impl Compressor {
    pub fn new(sample_rate: f32, cfg: CompressorConfig) -> Self {
        let mut comp = Self {
            sample_rate,
            cfg: cfg.clone(),
            attack_coeff: 0.0,
            release_coeff: 0.0,
            slope: 0.0,
            makeup_lin: 1.0,
            envelope_db: -96.0,
        };
        comp.configure(cfg);
        comp
    }

    pub fn configure(&mut self, cfg: CompressorConfig) {
        self.attack_coeff = (-1.0 / (cfg.attack_ms.max(0.1) * 0.001 * self.sample_rate)).exp();
        self.release_coeff = (-1.0 / (cfg.release_ms.max(1.0) * 0.001 * self.sample_rate)).exp();
        self.slope = 1.0 - 1.0 / cfg.ratio.max(1.0);
        self.makeup_lin = db_to_linear(cfg.makeup_gain_db);
        self.cfg = cfg;
    }
}

impl AudioProcessor for Compressor {
    #[inline]
    fn process(&mut self, samples: &mut [f32]) {
        if !self.cfg.enabled {
            return;
        }
        let attack_coeff = self.attack_coeff;
        let release_coeff = self.release_coeff;
        let threshold_db = self.cfg.threshold_db;
        let slope = self.slope;
        let makeup = self.makeup_lin;

        for frame in samples.as_chunks_mut::<2>().0 {
            let level = frame[0].abs().max(frame[1].abs());
            let level_db = linear_to_db(level);

            let coeff = if level_db > self.envelope_db {
                attack_coeff
            } else {
                release_coeff
            };
            self.envelope_db = coeff * self.envelope_db + (1.0 - coeff) * level_db;

            let over_db = self.envelope_db - threshold_db;
            let gain = if over_db > 0.0 {
                db_to_linear(-(over_db * slope)) * makeup
            } else {
                makeup
            };

            frame[0] *= gain;
            frame[1] *= gain;
        }
    }

    fn reset(&mut self) {
        self.envelope_db = -96.0;
    }
}

/// Stereo Peak + RMS meter producing UI-ready dB readings.
#[derive(Debug, Clone, Default)]
pub struct PeakMeter {
    last: ChannelMeter,
}

impl PeakMeter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn last(&self) -> ChannelMeter {
        self.last
    }

    pub fn analyze(&mut self, samples: &[f32]) -> ChannelMeter {
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        let mut count = 0_usize;

        for frame in samples.as_chunks::<2>().0 {
            let l = frame[0].abs();
            let r = frame[1].abs();
            peak_l = peak_l.max(l);
            peak_r = peak_r.max(r);
            sum_l += l * l;
            sum_r += r * r;
            count += 1;
        }

        let rms_l = if count > 0 {
            (sum_l / count as f32).sqrt()
        } else {
            0.0
        };
        let rms_r = if count > 0 {
            (sum_r / count as f32).sqrt()
        } else {
            0.0
        };

        self.last = ChannelMeter {
            peak_l_db: linear_to_db(peak_l),
            peak_r_db: linear_to_db(peak_r),
            rms_l_db: linear_to_db(rms_l),
            rms_r_db: linear_to_db(rms_r),
            spectrum_db: self.last.spectrum_db,
        };
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_gate_silences_below_threshold() {
        let cfg = NoiseGateConfig {
            enabled: true,
            threshold_db: -20.0,
            attack_ms: 1.0,
            hold_ms: 0.0,
            release_ms: 1.0,
        };
        let mut gate = NoiseGate::new(48_000.0, cfg);
        let mut quiet = vec![0.001_f32; 1024]; // -60 dB
        gate.process(&mut quiet);
        assert!(quiet.iter().all(|s| s.abs() < 1e-4));
    }

    #[test]
    fn compressor_attenuates_loud_signal() {
        let cfg = CompressorConfig {
            enabled: true,
            threshold_db: -20.0,
            ratio: 4.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            makeup_gain_db: 0.0,
        };
        let mut comp = Compressor::new(48_000.0, cfg);
        let mut loud = vec![0.8_f32; 4096];
        comp.process(&mut loud);
        assert!(loud[loud.len() - 1] < 0.4);
    }

    #[test]
    fn peak_meter_reports_expected_db() {
        let mut meter = PeakMeter::new();
        let buf = [0.5_f32, 0.25, -0.5, -0.25];
        let reading = meter.analyze(&buf);
        assert!((reading.peak_l_db - (-6.02)).abs() < 0.1);
        assert!((reading.peak_r_db - (-12.04)).abs() < 0.1);
    }
}
