//! The switches the running audio reads without blocking.

use std::sync::atomic::AtomicBool;

#[derive(Default)]
pub(crate) struct Controls {
    pub noise: AtomicBool,
    pub mute: AtomicBool,
    pub bypass: AtomicBool,
}

/// How long muting and unmuting take, long enough not to click.
const FADE_SECONDS: f32 = 0.005;

/// The volume that follows the mute switch.
pub(crate) struct Fader {
    gain: f32,
    step: f32,
}

impl Fader {
    /// Audio that starts muted is silent from its first sample.
    pub fn new(rate: u32, muted: bool) -> Self {
        Self {
            gain: if muted { 0.0 } else { 1.0 },
            step: 1.0 / (rate as f32 * FADE_SECONDS),
        }
    }

    /// The volume for the next sample.
    pub fn next(&mut self, muted: bool) -> f32 {
        self.gain = if muted {
            (self.gain - self.step).max(0.0)
        } else {
            (self.gain + self.step).min(1.0)
        };
        self.gain
    }
}
