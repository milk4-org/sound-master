use sound_master_core::{db_to_linear, ChannelDspConfig, ChannelMeter};

use crate::dynamics::{Compressor, NoiseGate, PeakMeter};
use crate::eq::ParametricEq;
use crate::spectrum::SpectrumAnalyzer;
use crate::{AudioProcessor, NoiseSuppressor, PassThroughDenoiser};

/// Complete per-channel DSP strip: Preamp -> Denoiser -> Gate -> EQ -> Compressor -> Smoothed Gain -> Meter + FFT.
pub struct ChannelStrip {
    sample_rate: f32,
    preamp_linear: f32,
    gain_target: f32,
    gain_current: f32,
    gain_smooth_coeff: f32,
    muted: bool,
    denoiser_enabled: bool,
    denoiser: Box<dyn NoiseSuppressor>,
    gate: NoiseGate,
    eq: ParametricEq,
    compressor: Compressor,
    meter: PeakMeter,
    spectrum: SpectrumAnalyzer,
}

impl ChannelStrip {
    pub fn new(sample_rate: f32, cfg: &ChannelDspConfig) -> Self {
        Self::with_denoiser(sample_rate, cfg, Box::new(PassThroughDenoiser::new()))
    }

    pub fn with_denoiser(
        sample_rate: f32,
        cfg: &ChannelDspConfig,
        mut denoiser: Box<dyn NoiseSuppressor>,
    ) -> Self {
        denoiser.set_strength(cfg.ai_denoiser.strength);
        let effective_preamp = Self::effective_preamp_db(sample_rate, cfg);
        // ~5 ms one-pole de-zippering coefficient for click-free volume/mute transitions.
        let smooth_coeff = 1.0 - (-1.0 / (0.005 * sample_rate.max(8000.0))).exp();
        Self {
            sample_rate,
            preamp_linear: db_to_linear(effective_preamp),
            gain_target: 1.0,
            gain_current: 1.0,
            gain_smooth_coeff: smooth_coeff,
            muted: false,
            denoiser_enabled: cfg.ai_denoiser.enabled,
            denoiser,
            gate: NoiseGate::new(sample_rate, cfg.gate.clone()),
            eq: ParametricEq::new(sample_rate, &cfg.eq_bands),
            compressor: Compressor::new(sample_rate, cfg.compressor.clone()),
            meter: PeakMeter::new(),
            spectrum: SpectrumAnalyzer::new(sample_rate),
        }
    }

    fn effective_preamp_db(sample_rate: f32, cfg: &ChannelDspConfig) -> f32 {
        if cfg.auto_preamp && cfg.eq_enabled {
            let boost = ParametricEq::max_boost_db(&cfg.eq_bands, sample_rate);
            -boost
        } else {
            cfg.preamp_db
        }
    }

    pub fn set_volume_db(&mut self, volume_db: f32) {
        self.gain_target = db_to_linear(volume_db);
    }

    pub fn set_mute(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn update_dsp(&mut self, cfg: &ChannelDspConfig) {
        self.preamp_linear = db_to_linear(Self::effective_preamp_db(self.sample_rate, cfg));
        self.denoiser_enabled = cfg.ai_denoiser.enabled;
        self.denoiser.set_strength(cfg.ai_denoiser.strength);
        self.gate.configure(cfg.gate.clone());
        self.eq.configure(cfg.eq_enabled, &cfg.eq_bands);
        self.compressor.configure(cfg.compressor.clone());
    }

    pub fn last_meter(&self) -> ChannelMeter {
        self.meter.last()
    }

    #[inline]
    pub fn process_and_meter(&mut self, samples: &mut [f32]) -> ChannelMeter {
        let target = if self.muted { 0.0 } else { self.gain_target };

        if self.muted && self.gain_current < 1e-5 {
            self.gain_current = 0.0;
            samples.fill(0.0);
            self.spectrum.clear();
            return self.meter.analyze(samples);
        }

        if (self.preamp_linear - 1.0).abs() > 1e-4 {
            for s in samples.iter_mut() {
                *s *= self.preamp_linear;
            }
        }

        if self.denoiser_enabled {
            self.denoiser.process(samples);
        }
        self.gate.process(samples);
        self.eq.process(samples);
        self.compressor.process(samples);

        let coeff = self.gain_smooth_coeff;
        if (self.gain_current - target).abs() < 1e-5 {
            self.gain_current = target;
            for s in samples.iter_mut() {
                *s = (*s * target).clamp(-1.0, 1.0);
            }
        } else {
            for frame in samples.as_chunks_mut::<2>().0 {
                self.gain_current += coeff * (target - self.gain_current);
                frame[0] = (frame[0] * self.gain_current).clamp(-1.0, 1.0);
                frame[1] = (frame[1] * self.gain_current).clamp(-1.0, 1.0);
            }
        }

        let mut reading = self.meter.analyze(samples);
        reading.spectrum_db = self.spectrum.analyze_stereo(samples);
        reading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muted_strip_ramps_smoothly_to_silence() {
        let cfg = ChannelDspConfig::default_5band();
        let mut strip = ChannelStrip::new(48_000.0, &cfg);
        strip.set_mute(true);
        let mut buf = vec![0.5_f32; 8192];
        let _ = strip.process_and_meter(&mut buf);
        // First sample is smoothly ramped, tail reaches silence.
        assert!(buf[0] > 0.1, "expected smooth ramp start, got {}", buf[0]);
        assert!(buf[buf.len() - 1].abs() < 1e-4, "expected silent tail");

        let mut second = vec![0.5_f32; 256];
        let meter = strip.process_and_meter(&mut second);
        assert!(second.iter().all(|&v| v == 0.0));
        assert_eq!(meter.peak_l_db, -96.0);
    }
}
