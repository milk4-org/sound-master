//! Platform-independent, real-time safe DSP engine for `sound-master`.
//!
//! All [`AudioProcessor::process`] implementations are designed to run on real-time
//! audio threads without heap allocations, mutex locks, or blocking I/O.

pub mod biquad;
pub mod denoiser;
pub mod dynamics;
pub mod eq;
pub mod spectrum;
pub mod strip;

pub use biquad::Biquad;
pub use denoiser::DeepFilterDenoiser;
pub use dynamics::{Compressor, NoiseGate, PeakMeter};
pub use eq::ParametricEq;
pub use spectrum::SpectrumAnalyzer;
pub use strip::ChannelStrip;

/// Convenient re-exports for DSP consumers.
pub mod prelude {
    pub use crate::{
        AudioProcessor, Biquad, ChannelStrip, Compressor, DeepFilterDenoiser, NoiseGate,
        NoiseSuppressor, ParametricEq, PassThroughDenoiser, PeakMeter, SpectrumAnalyzer,
    };
}

/// Real-time safe audio processor operating in-place on interleaved or mono f32 buffers.
///
/// Implementations must NOT allocate memory, lock mutexes, or perform I/O inside `process`.
pub trait AudioProcessor: Send + Sync {
    fn process(&mut self, samples: &mut [f32]);
    fn reset(&mut self);
}

/// Pluggable AI / spectral noise suppressor abstraction.
///
/// Phase 1 ships with `PassThroughDenoiser`; Phase 2 plugs in DeepFilterNet behind this trait.
pub trait NoiseSuppressor: AudioProcessor {
    fn set_strength(&mut self, strength: f32);
    fn latency_samples(&self) -> usize;
}

/// Zero-latency pass-through denoiser used when AI denoising is disabled or in mock/test runs.
#[derive(Debug, Default)]
pub struct PassThroughDenoiser {
    strength: f32,
}

impl PassThroughDenoiser {
    pub fn new() -> Self {
        Self { strength: 0.0 }
    }
}

impl AudioProcessor for PassThroughDenoiser {
    fn process(&mut self, _samples: &mut [f32]) {}
    fn reset(&mut self) {}
}

impl NoiseSuppressor for PassThroughDenoiser {
    fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
    }

    fn latency_samples(&self) -> usize {
        0
    }
}
