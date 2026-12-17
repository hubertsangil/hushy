//! Peak levels of the running audio, written by the audio callbacks and read by
//! [`crate::Engine::meters`] without blocking them.

use std::sync::atomic::{AtomicU32, Ordering};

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
}

/// The highest sample magnitude since the last [`Peak::take`].
#[derive(Default)]
pub(crate) struct Peak(AtomicU32);

impl Peak {
    pub fn add(&self, samples: &[f32]) {
        let peak = samples.iter().fold(0.0, |peak: f32, s| peak.max(s.abs()));
        // Non-negative floats sort the same way as their bits.
        self.0.fetch_max(peak.to_bits(), Ordering::Relaxed);
    }

    pub fn take(&self) -> Meter {
        let peak = f32::from_bits(self.0.swap(0, Ordering::Relaxed));
        Meter {
            db: (20.0 * peak.log10()).max(FLOOR_DB),
            clipped: peak >= CLIP,
        }
    }
}

#[derive(Default)]
pub(crate) struct Levels {
    pub input: Peak,
    pub output: Peak,
}

impl Levels {
    pub fn take(&self) -> Meters {
        Meters {
            input: self.input.take(),
            output: self.output.take(),
        }
    }
}
