use std::time::Duration;

use dfn3_rs::{Denoiser, ALGORITHM_DELAY, FRAME_SIZE};

use crate::{AudioProcessor, NoiseSuppressor};

const FIFO_CAP: usize = FRAME_SIZE * 8; // 3840 mono samples (80 ms capacity)

/// Allocation-free real-time DeepFilterNet3 denoiser implementing [`NoiseSuppressor`].
///
/// Adapts arbitrary PipeWire quantum sizes (64, 128, 256, 512, ...) to DeepFilterNet3's
/// fixed 480-sample (10 ms @ 48 kHz) hop size using fixed-size ring buffers.
pub struct DeepFilterDenoiser {
    inner: Denoiser,
    strength: f32,
    in_buf: [f32; FIFO_CAP],
    in_len: usize,
    out_buf: [f32; FIFO_CAP],
    out_read: usize,
    out_len: usize,
    frame_in: [f32; FRAME_SIZE],
    frame_out: [f32; FRAME_SIZE],
}

impl Default for DeepFilterDenoiser {
    fn default() -> Self {
        Self::new()
    }
}

impl DeepFilterDenoiser {
    /// Construct outside the real-time audio thread (loads embedded DeepFilterNet3 weights).
    pub fn new() -> Self {
        let mut inner = Denoiser::new();
        inner.set_attenuation_limit(30.0);
        Self {
            inner,
            strength: 0.8,
            in_buf: [0.0; FIFO_CAP],
            in_len: 0,
            out_buf: [0.0; FIFO_CAP],
            out_read: 0,
            out_len: 0,
            frame_in: [0.0; FRAME_SIZE],
            frame_out: [0.0; FRAME_SIZE],
        }
    }

    /// Map normalized strength [0.0, 1.0] to DeepFilterNet3 attenuation limit in dB.
    /// 0.0 -> 0 dB (bypass/sleep), 0.5 -> 20 dB, 0.8 -> 40 dB, 1.0 -> 100 dB (full suppression).
    fn strength_to_atten_db(strength: f32) -> f32 {
        let s = strength.clamp(0.0, 1.0);
        if s <= 0.01 {
            0.0
        } else if s >= 0.99 {
            100.0
        } else {
            // Smooth perceptual curve from 6 dB to 60 dB
            6.0 + 54.0 * s * s
        }
    }

    fn push_frame_out(&mut self) {
        for &s in &self.frame_out {
            if self.out_len < FIFO_CAP {
                let write_idx = (self.out_read + self.out_len) % FIFO_CAP;
                self.out_buf[write_idx] = s;
                self.out_len += 1;
            }
        }
    }

    fn pop_out(&mut self) -> f32 {
        if self.out_len == 0 {
            return 0.0;
        }
        let val = self.out_buf[self.out_read];
        self.out_read = (self.out_read + 1) % FIFO_CAP;
        self.out_len -= 1;
        val
    }
}

impl AudioProcessor for DeepFilterDenoiser {
    fn process(&mut self, samples: &mut [f32]) {
        // Interleaved stereo: downmix to mono, frame into 480-sample hops, write mono back to L/R.
        let frames = samples.as_chunks_mut::<2>().0;
        for frame in frames.iter() {
            let mono = 0.5 * (frame[0] + frame[1]);
            if self.in_len < FIFO_CAP {
                self.in_buf[self.in_len] = mono;
                self.in_len += 1;
            }

            while self.in_len >= FRAME_SIZE {
                self.frame_in.copy_from_slice(&self.in_buf[..FRAME_SIZE]);
                self.in_buf.copy_within(FRAME_SIZE..self.in_len, 0);
                self.in_len -= FRAME_SIZE;

                let _lsnr = self.inner.process(&self.frame_in, &mut self.frame_out);
                self.push_frame_out();
            }
        }

        for frame in frames.iter_mut() {
            let y = self.pop_out();
            frame[0] = y;
            frame[1] = y;
        }
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.in_len = 0;
        self.out_read = 0;
        self.out_len = 0;
    }
}

impl NoiseSuppressor for DeepFilterDenoiser {
    fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
        let db = Self::strength_to_atten_db(self.strength);
        self.inner
            .set_attenuation_limit_smooth(db, Duration::from_millis(40));
    }

    fn latency_samples(&self) -> usize {
        ALGORITHM_DELAY + FRAME_SIZE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deepfilter_handles_arbitrary_pipewire_quantums_without_nan() {
        let mut denoiser = DeepFilterDenoiser::new();
        denoiser.set_strength(0.85);

        for quantum in [64_usize, 128, 256, 512] {
            let mut buf = vec![0.0_f32; quantum * 2];
            for (i, frame) in buf.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let s = ((i as f32 * 0.13).sin()) * 0.15;
                frame[0] = s;
                frame[1] = s;
            }
            denoiser.process(&mut buf);
            assert!(buf.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn deepfilter_suppresses_stationary_noise() {
        let mut denoiser = DeepFilterDenoiser::new();
        denoiser.set_strength(1.0);

        // Simple deterministic LCG pseudo-white noise across ~0.5s (50 frames of 480 mono)
        let mut seed: u32 = 0x1234_5678;
        let mut raw_energy = 0.0_f32;
        let mut out_energy = 0.0_f32;

        for block in 0..60 {
            let mut buf = vec![0.0_f32; FRAME_SIZE * 2];
            for frame in buf.as_chunks_mut::<2>().0 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let n = ((seed >> 9) as f32 / (1_u32 << 23) as f32) * 2.0 - 1.0;
                let sample = n * 0.08;
                frame[0] = sample;
                frame[1] = sample;
                if block >= 20 {
                    raw_energy += sample * sample;
                }
            }
            denoiser.process(&mut buf);
            if block >= 20 {
                for frame in buf.as_chunks::<2>().0 {
                    out_energy += frame[0] * frame[0];
                }
            }
        }

        assert!(
            out_energy < raw_energy * 0.25,
            "expected >6dB noise suppression, raw={raw_energy}, out={out_energy}"
        );
    }
}
