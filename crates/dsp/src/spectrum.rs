use std::f32::consts::PI;
use std::sync::Arc;

use realfft::num_complex::Complex32;
use realfft::{RealFftPlanner, RealToComplex};
use sound_master_core::{linear_to_db, SPECTRUM_BANDS};

const FFT_SIZE: usize = 512;
const BINS: usize = FFT_SIZE / 2 + 1;

/// Allocation-free real-time 24-band logarithmic FFT spectrum analyzer (20 Hz - 20 kHz).
pub struct SpectrumAnalyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    window: [f32; FFT_SIZE],
    ring: [f32; FFT_SIZE],
    ring_pos: usize,
    scratch_in: [f32; FFT_SIZE],
    scratch_out: [Complex32; BINS],
    fft_scratch: Vec<Complex32>,
    band_ranges: [(usize, usize); SPECTRUM_BANDS],
    smoothed_db: [f32; SPECTRUM_BANDS],
}

impl SpectrumAnalyzer {
    pub fn new(sample_rate: f32) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let fft_scratch = fft.make_scratch_vec();

        let mut window = [0.0_f32; FFT_SIZE];
        for (i, w) in window.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
        }

        let bin_hz = sample_rate.max(8000.0) / FFT_SIZE as f32;
        let log_min = 20.0_f32.ln();
        let log_max = 20_000.0_f32.ln();
        let mut band_ranges = [(1_usize, 1_usize); SPECTRUM_BANDS];
        for (i, range) in band_ranges.iter_mut().enumerate() {
            let f0 = (log_min + (i as f32 / SPECTRUM_BANDS as f32) * (log_max - log_min)).exp();
            let f1 =
                (log_min + ((i + 1) as f32 / SPECTRUM_BANDS as f32) * (log_max - log_min)).exp();
            let lo = ((f0 / bin_hz).floor() as usize).clamp(1, BINS - 1);
            let hi = ((f1 / bin_hz).ceil() as usize).clamp(lo, BINS - 1);
            *range = (lo, hi);
        }

        Self {
            fft,
            window,
            ring: [0.0; FFT_SIZE],
            ring_pos: 0,
            scratch_in: [0.0; FFT_SIZE],
            scratch_out: [Complex32::default(); BINS],
            fft_scratch,
            band_ranges,
            smoothed_db: [-96.0; SPECTRUM_BANDS],
        }
    }

    /// Push interleaved stereo samples and return smoothed 24-band spectrum in dB.
    pub fn analyze_stereo(&mut self, samples: &[f32]) -> [f32; SPECTRUM_BANDS] {
        for frame in samples.as_chunks::<2>().0 {
            self.ring[self.ring_pos] = 0.5 * (frame[0] + frame[1]);
            self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
        }

        for i in 0..FFT_SIZE {
            let idx = (self.ring_pos + i) % FFT_SIZE;
            self.scratch_in[i] = self.ring[idx] * self.window[i];
        }

        if self
            .fft
            .process_with_scratch(&mut self.scratch_in, &mut self.scratch_out, &mut self.fft_scratch)
            .is_ok()
        {
            let norm = 2.0 / FFT_SIZE as f32;
            for (i, &(lo, hi)) in self.band_ranges.iter().enumerate() {
                let mut peak = 0.0_f32;
                for c in &self.scratch_out[lo..=hi] {
                    let mag = (c.re * c.re + c.im * c.im).sqrt() * norm;
                    if mag > peak {
                        peak = mag;
                    }
                }
                let db = linear_to_db(peak);
                // Fast attack, smooth visual decay
                let prev = self.smoothed_db[i];
                self.smoothed_db[i] = if db > prev {
                    prev * 0.35 + db * 0.65
                } else {
                    prev * 0.80 + db * 0.20
                };
            }
        }

        self.smoothed_db
    }

    pub fn clear(&mut self) {
        self.ring.fill(0.0);
        self.smoothed_db.fill(-96.0);
    }
}
