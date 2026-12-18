//! Peak levels of the running audio, written by the audio callbacks and read by
//! [`crate::Engine::meters`] without blocking them.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::controls::Value;

/// What silence reads as, in dBFS.
const FLOOR_DB: f32 = -120.0;
/// The loudest sample, as a fraction of full scale, that is not yet clipping.
const CLIP: f32 = 0.999;

/// One meter's reading over the time since it was last read.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Meter {
    /// The peak in dBFS, from -120 (silence) up.
    pub db: f32,
    /// Whether the signal reached full scale.
    pub clipped: bool,
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Meters {
    /// The microphone as it arrives, the loudest of its channels.
    pub input: Meter,
    /// What is sent to the output.
    pub output: Meter,
    /// The microphone after input gain.
    pub gained: Meter,
    /// What the gate listens to: the voice after the equalizer.
    pub gate: Meter,
    /// The most noise cancellation took off the level of any 10 ms, in dB.
    pub removed_db: f32,
    /// The most the compressor turned the voice down, in dB.
    pub compressed_db: f32,
    /// The most the limiter turned the voice down, in dB.
    pub limited_db: f32,
    /// The delay between the microphone and what is sent to the output, from the
    /// buffers in use. It leaves out what the devices add inside themselves.
    pub latency_ms: f32,
}

/// The highest sample magnitude since the last [`Peak::take`].
#[derive(Default)]
pub(crate) struct Peak(AtomicU32);

impl Peak {
    /// Returns the peak of `samples`.
    // Non-negative floats sort the same way as their bits.
    pub fn add(&self, samples: &[f32]) -> f32 {
        let peak = samples.iter().fold(0.0, |peak: f32, s| peak.max(s.abs()));
        self.raise(peak);
        peak
    }

    /// Keeps `value` if it is the highest so far. It must not be negative.
    pub fn raise(&self, value: f32) {
        self.0.fetch_max(value.to_bits(), Ordering::Relaxed);
    }

    pub fn take_value(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Ordering::Relaxed))
    }

    pub fn take(&self) -> Meter {
        let peak = self.take_value();
        Meter {
            db: (20.0 * peak.log10()).max(FLOOR_DB),
            clipped: peak >= CLIP,
        }
    }
}

/// The level of one microphone, while the engine listens to them all.
#[derive(Clone, Debug, serde::Serialize)]
pub struct InputLevel {
    /// The microphone's device id.
    pub id: String,
    /// Its sample rate, if it could be read.
    pub rate: Option<u32>,
    pub meter: Meter,
}

#[derive(Default)]
pub(crate) struct Levels {
    pub input: Peak,
    /// The same as `input`, for [`crate::Engine::input_levels`], which reads it
    /// apart from the meters.
    pub listened: Peak,
    pub output: Peak,
    pub gained: Peak,
    pub gate: Peak,
    pub removed_db: Peak,
    pub compressed_db: Peak,
    pub limited_db: Peak,
    /// The latest reading, not a peak.
    pub latency_ms: Value,
}

impl Levels {
    pub fn take(&self) -> Meters {
        Meters {
            input: self.input.take(),
            output: self.output.take(),
            gained: self.gained.take(),
            gate: self.gate.take(),
            removed_db: self.removed_db.take_value(),
            compressed_db: self.compressed_db.take_value(),
            limited_db: self.limited_db.take_value(),
            latency_ms: self.latency_ms.get(),
        }
    }
}
