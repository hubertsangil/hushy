//! The compressor: turns the voice down by a ratio while it is louder than the
//! threshold, then makes up the level.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::controls::{Controls, Ramp, Value};
use crate::meters::Levels;

/// How long letting go takes when the compressor is switched off.
const OFF_SECONDS: f32 = 0.005;
/// How long a new makeup gain takes to arrive.
const MAKEUP_SECONDS: f32 = 0.02;
/// Less reduction than this, in dB, is none: it would never quite reach 0.
const NONE_DB: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Compressor {
    /// Sound over this is turned down, -60 to 0 dBFS.
    pub threshold_db: f32,
    /// How many dB over the threshold go in for each dB that comes out, 1 to 20.
    pub ratio: f32,
    /// The time constant of turning down, 0.1 to 100 ms.
    pub attack_ms: f32,
    /// The time constant of letting go, 10 to 1000 ms.
    pub release_ms: f32,
    /// Added after, 0 to 24 dB.
    pub makeup_db: f32,
}

impl Default for Compressor {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 3.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            makeup_db: 3.0,
        }
    }
}

impl Compressor {
    pub(crate) fn in_range(self) -> Self {
        Self {
            threshold_db: self.threshold_db.clamp(-60.0, 0.0),
            ratio: self.ratio.clamp(1.0, 20.0),
            attack_ms: self.attack_ms.clamp(0.1, 100.0),
            release_ms: self.release_ms.clamp(10.0, 1000.0),
            makeup_db: self.makeup_db.clamp(0.0, 24.0),
        }
    }
}

/// The compressor's settings, as shared with the audio callbacks.
#[derive(Default)]
pub(crate) struct CompressorControls {
    threshold_db: Value,
    ratio: Value,
    attack_ms: Value,
    release_ms: Value,
    makeup_db: Value,
}

impl CompressorControls {
    pub fn set(&self, compressor: Compressor) {
        self.threshold_db.set(compressor.threshold_db);
        self.ratio.set(compressor.ratio);
        self.attack_ms.set(compressor.attack_ms);
        self.release_ms.set(compressor.release_ms);
        self.makeup_db.set(compressor.makeup_db);
    }
}

/// How much of the distance to a target is left after each sample, for a time
/// constant of `milliseconds`.
pub(crate) fn coefficient(rate: f32, milliseconds: f32) -> f32 {
    (-1000.0 / (rate * milliseconds)).exp()
}

/// The level of a sample in dBFS, low enough for silence that nothing is over.
pub(crate) fn level_db(sample: f32) -> f32 {
    20.0 * sample.abs().max(1e-10).log10()
}

pub(crate) struct LevelCompressor {
    controls: Arc<Controls>,
    levels: Arc<Levels>,
    rate: f32,
    /// The settings, taken up once a block. A threshold of infinity is off.
    threshold_db: f32,
    slope: f32,
    attack: f32,
    release: f32,
    makeup_db: f32,
    makeup: Ramp,
    /// The reduction now, in dB, and the most this block.
    reduction_db: f32,
    most: f32,
}

impl LevelCompressor {
    pub fn new(rate: u32, controls: Arc<Controls>, levels: Arc<Levels>) -> Self {
        let mut compressor = Self {
            makeup: Ramp::new(0.0, rate, MAKEUP_SECONDS),
            controls,
            levels,
            rate: rate as f32,
            threshold_db: f32::INFINITY,
            slope: 0.0,
            attack: 0.0,
            release: 0.0,
            makeup_db: 0.0,
            reduction_db: 0.0,
            most: 0.0,
        };
        compressor.update();
        // Audio begins with the makeup gain already in place.
        compressor.makeup = Ramp::new(compressor.makeup_db, rate, MAKEUP_SECONDS);
        compressor
    }

    /// Takes up the settings as they stand, and reports the reduction; called
    /// once a block.
    pub fn update(&mut self) {
        let controls = &self.controls.compressor;
        let on = self.controls.compressor_on.load(Ordering::Relaxed)
            && !self.controls.bypass.load(Ordering::Relaxed);
        self.attack = coefficient(self.rate, controls.attack_ms.get());
        if on {
            self.threshold_db = controls.threshold_db.get();
            self.slope = 1.0 - 1.0 / controls.ratio.get();
            self.release = coefficient(self.rate, controls.release_ms.get());
            self.makeup_db = controls.makeup_db.get();
        } else {
            self.threshold_db = f32::INFINITY;
            self.release = coefficient(self.rate, OFF_SECONDS * 1000.0);
            self.makeup_db = 0.0;
        }
        self.levels.compressed_db.raise(self.most);
        self.most = 0.0;
    }

    pub fn process(&mut self, sample: f32) -> f32 {
        let makeup_db = self.makeup.next(self.makeup_db);
        if self.reduction_db == 0.0 && self.threshold_db == f32::INFINITY {
            return if makeup_db == 0.0 {
                sample
            } else {
                sample * 10f32.powf(makeup_db / 20.0)
            };
        }
        let over = level_db(sample) - self.threshold_db;
        let wanted = if over > 0.0 { over * self.slope } else { 0.0 };
        let keep = if wanted > self.reduction_db {
            self.attack
        } else {
            self.release
        };
        let reduction = wanted + (self.reduction_db - wanted) * keep;
        self.reduction_db = if reduction < NONE_DB { 0.0 } else { reduction };
        self.most = self.most.max(self.reduction_db);
        sample * 10f32.powf((makeup_db - self.reduction_db) / 20.0)
    }
}
