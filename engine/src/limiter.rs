//! The limiter: the last stage that changes the level. It turns a peak down at
//! once to the ceiling, then lets go over the release time. It does not look
//! ahead, so it adds no delay.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::compressor::{coefficient, level_db};
use crate::controls::{Controls, Value};
use crate::meters::Levels;

/// How long letting go takes when the limiter is switched off.
const OFF_SECONDS: f32 = 0.005;
/// Less reduction than this, in dB, is none: it would never quite reach 0.
const NONE_DB: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Limiter {
    /// No sample goes over this, -24 to 0 dBFS.
    pub ceiling_db: f32,
    /// The time constant of letting go, 1 to 1000 ms.
    pub release_ms: f32,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            ceiling_db: -1.0,
            release_ms: 50.0,
        }
    }
}

impl Limiter {
    pub(crate) fn in_range(self) -> Self {
        Self {
            ceiling_db: self.ceiling_db.clamp(-24.0, 0.0),
            release_ms: self.release_ms.clamp(1.0, 1000.0),
        }
    }
}

/// The limiter's settings, as shared with the audio callbacks.
#[derive(Default)]
pub(crate) struct LimiterControls {
    ceiling_db: Value,
    release_ms: Value,
}

impl LimiterControls {
    pub fn set(&self, limiter: Limiter) {
        self.ceiling_db.set(limiter.ceiling_db);
        self.release_ms.set(limiter.release_ms);
    }
}

impl Controls {
    /// The largest sample that may be sent: the ceiling while the limiter is at
    /// work, full scale otherwise.
    pub fn ceiling(&self) -> f32 {
        if self.limiter_on.load(Ordering::Relaxed) && !self.bypass.load(Ordering::Relaxed) {
            10f32.powf(self.limiter.ceiling_db.get() / 20.0)
        } else {
            1.0
        }
    }
}

pub(crate) struct PeakLimiter {
    controls: Arc<Controls>,
    levels: Arc<Levels>,
    rate: f32,
    /// The settings, taken up once a block. A ceiling of infinity is off.
    ceiling_db: f32,
    ceiling: f32,
    release: f32,
    /// The reduction now, in dB, and the most this block.
    reduction_db: f32,
    most: f32,
}

impl PeakLimiter {
    pub fn new(rate: u32, controls: Arc<Controls>, levels: Arc<Levels>) -> Self {
        let mut limiter = Self {
            controls,
            levels,
            rate: rate as f32,
            ceiling_db: f32::INFINITY,
            ceiling: f32::INFINITY,
            release: 0.0,
            reduction_db: 0.0,
            most: 0.0,
        };
        limiter.update();
        limiter
    }

    /// Takes up the settings as they stand, and reports the reduction; called
    /// once a block.
    pub fn update(&mut self) {
        let controls = &self.controls.limiter;
        let on = self.controls.limiter_on.load(Ordering::Relaxed)
            && !self.controls.bypass.load(Ordering::Relaxed);
        if on {
            self.ceiling_db = controls.ceiling_db.get();
            self.ceiling = self.controls.ceiling();
            self.release = coefficient(self.rate, controls.release_ms.get());
        } else {
            self.ceiling_db = f32::INFINITY;
            self.ceiling = f32::INFINITY;
            self.release = coefficient(self.rate, OFF_SECONDS * 1000.0);
        }
        self.levels.limited_db.raise(self.most);
        self.most = 0.0;
    }

    pub fn process(&mut self, sample: f32) -> f32 {
        if self.reduction_db == 0.0 && sample.abs() <= self.ceiling {
            return sample;
        }
        let wanted = (level_db(sample) - self.ceiling_db).max(0.0);
        let reduction = if wanted > self.reduction_db {
            wanted
        } else {
            wanted + (self.reduction_db - wanted) * self.release
        };
        self.reduction_db = if reduction < NONE_DB { 0.0 } else { reduction };
        self.most = self.most.max(self.reduction_db);
        // Rounding can leave a hair over the ceiling.
        (sample * 10f32.powf(-self.reduction_db / 20.0)).clamp(-self.ceiling, self.ceiling)
    }
}
