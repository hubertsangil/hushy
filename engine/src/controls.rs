//! The settings the running audio reads without blocking, and how it eases from
//! one value to the next so that no change clicks.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::compressor::CompressorControls;
use crate::eq::{BANDS, BandControls};
use crate::gate::GateControls;
use crate::limiter::LimiterControls;

#[derive(Default)]
pub(crate) struct Controls {
    pub noise: AtomicBool,
    pub mute: AtomicBool,
    pub bypass: AtomicBool,
    pub eq_on: AtomicBool,
    pub eq: [BandControls; BANDS],
    pub gate_on: AtomicBool,
    pub gate: GateControls,
    pub compressor_on: AtomicBool,
    pub compressor: CompressorControls,
    pub limiter_on: AtomicBool,
    pub limiter: LimiterControls,
    /// The voice pad: -100 (warm) to 100 (bright), and 0 to 100 of room.
    pub tone: Value,
    pub room: Value,
    /// Held while the user listens without the voice settings.
    pub compare: AtomicBool,
    /// How much louder to make the microphone, as a factor; 1 while gain is off.
    pub gain: Value,
    /// The share of the cleaned signal in what noise cancellation puts out, 0 to 1.
    pub strength: Value,
}

impl Controls {
    /// Whether tone, room and bands are all to be left out.
    pub fn voice_off(&self) -> bool {
        !self.eq_on.load(Ordering::Relaxed)
            || self.bypass.load(Ordering::Relaxed)
            || self.compare.load(Ordering::Relaxed)
    }
}

/// A number shared with the audio callbacks.
#[derive(Default)]
pub(crate) struct Value(AtomicU32);

impl Value {
    pub fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// A value that moves to its target in a straight line, over a fixed time.
pub(crate) struct Ramp {
    value: f32,
    target: f32,
    step: f32,
    /// Samples the move takes.
    length: f32,
}

impl Ramp {
    /// Starts at `value`, so that audio begins with the settings already in place.
    pub fn new(value: f32, rate: u32, seconds: f32) -> Self {
        Self {
            value,
            target: value,
            step: 0.0,
            length: rate as f32 * seconds,
        }
    }

    /// The value for the next sample.
    pub fn next(&mut self, target: f32) -> f32 {
        if target != self.target {
            self.target = target;
            self.step = (target - self.value) / self.length;
        }
        if self.value != target {
            self.value += self.step;
            let passed = if self.step > 0.0 {
                self.value >= target
            } else {
                self.value <= target
            };
            if passed {
                self.value = target;
            }
        }
        self.value
    }
}
