//! The gate: silences the voice while it is quieter than the threshold.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::controls::{Controls, Value};
use crate::meters::Levels;

/// How fast the level the gate listens to falls, so that it does not follow each
/// swing of the wave.
const FALL_SECONDS: f32 = 0.01;
/// How long opening takes when the gate is switched off.
const OFF_SECONDS: f32 = 0.005;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Gate {
    /// Sound below this is silenced, -80 to 0 dBFS.
    pub threshold_db: f32,
    /// How long opening takes, 0.1 to 100.
    pub attack_ms: f32,
    /// How long it stays open after the sound drops, 0 to 1000.
    pub hold_ms: f32,
    /// How long closing takes, 10 to 1000.
    pub release_ms: f32,
}

impl Default for Gate {
    fn default() -> Self {
        Self {
            threshold_db: -45.0,
            attack_ms: 3.0,
            hold_ms: 120.0,
            release_ms: 150.0,
        }
    }
}

impl Gate {
    pub(crate) fn in_range(self) -> Self {
        Self {
            threshold_db: self.threshold_db.clamp(-80.0, 0.0),
            attack_ms: self.attack_ms.clamp(0.1, 100.0),
            hold_ms: self.hold_ms.clamp(0.0, 1000.0),
            release_ms: self.release_ms.clamp(10.0, 1000.0),
        }
    }
}

/// The gate's settings, as shared with the audio callbacks.
#[derive(Default)]
pub(crate) struct GateControls {
    threshold_db: Value,
    attack_ms: Value,
    hold_ms: Value,
    release_ms: Value,
}

impl GateControls {
    pub fn set(&self, gate: Gate) {
        self.threshold_db.set(gate.threshold_db);
        self.attack_ms.set(gate.attack_ms);
        self.hold_ms.set(gate.hold_ms);
        self.release_ms.set(gate.release_ms);
    }
}

pub(crate) struct NoiseGate {
    controls: Arc<Controls>,
    levels: Arc<Levels>,
    rate: f32,
    /// The settings as samples and gain per sample, taken up once a block.
    threshold: f32,
    hold: u32,
    rise: f32,
    fall: f32,
    /// The level listened to, and the loudest it has been this block.
    level: f32,
    loudest: f32,
    level_fall: f32,
    /// Samples left before closing may begin.
    held: u32,
    /// How open the gate is, 0 to 1.
    open: f32,
}

impl NoiseGate {
    pub fn new(rate: u32, controls: Arc<Controls>, levels: Arc<Levels>) -> Self {
        let rate = rate as f32;
        let mut gate = Self {
            // Already open while off, so that audio begins untouched.
            open: if controls.gate_on.load(Ordering::Relaxed) {
                0.0
            } else {
                1.0
            },
            controls,
            levels,
            rate,
            threshold: 0.0,
            hold: 0,
            rise: 1.0,
            fall: 1.0,
            level: 0.0,
            loudest: 0.0,
            level_fall: (-1.0 / (rate * FALL_SECONDS)).exp(),
            held: 0,
        };
        gate.update();
        gate
    }

    /// Takes up the settings as they stand, and reports the level; called once
    /// a block.
    pub fn update(&mut self) {
        let controls = &self.controls.gate;
        let samples = |milliseconds: f32| milliseconds * self.rate / 1000.0;
        let on = self.controls.gate_on.load(Ordering::Relaxed)
            && !self.controls.bypass.load(Ordering::Relaxed);
        // A threshold of nothing keeps the gate open.
        (self.threshold, self.hold, self.rise) = if on {
            (
                10f32.powf(controls.threshold_db.get() / 20.0),
                samples(controls.hold_ms.get()) as u32,
                1.0 / samples(controls.attack_ms.get()),
            )
        } else {
            (0.0, 0, 1.0 / (self.rate * OFF_SECONDS))
        };
        self.fall = 1.0 / samples(controls.release_ms.get());
        self.levels.gate.raise(self.loudest);
        self.loudest = 0.0;
    }

    pub fn process(&mut self, sample: f32) -> f32 {
        let level = sample.abs().max(self.level * self.level_fall);
        // Silence must not leave numbers so small that they slow the processor.
        self.level = if level < 1e-20 { 0.0 } else { level };
        self.loudest = self.loudest.max(self.level);
        if self.level >= self.threshold {
            self.held = self.hold;
            self.open = (self.open + self.rise).min(1.0);
        } else if self.held > 0 {
            self.held -= 1;
            // An opening that has begun is finished.
            self.open = (self.open + self.rise).min(1.0);
        } else {
            self.open = (self.open - self.fall).max(0.0);
        }
        sample * self.open
    }
}
