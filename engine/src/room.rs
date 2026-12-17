//! Room: a short reverb, four damped combs side by side into two all-passes
//! (Schroeder's). Only the echo is delayed; the voice itself passes straight on.

use std::sync::Arc;

use crate::controls::{Controls, Ramp};

/// Delay lengths in seconds, unrelated enough that their echoes do not pile up.
const COMBS: [f64; 4] = [0.0253, 0.0269, 0.0290, 0.0307];
const ALLPASSES: [f64; 2] = [0.0126, 0.0051];
/// How long the echo takes to fall by 60 dB, from the least room to the most.
const DECAY_SECONDS: [f64; 2] = [0.2, 0.8];
/// The echo's strength beside the voice at the most room.
const MOST_WET: f64 = 0.25;
/// How much of each echo's brightness is lost on the next.
const DAMPING: f64 = 0.3;
/// How long a new setting takes to arrive.
const EASE_SECONDS: f32 = 0.02;

/// Silence must not leave numbers so small that they slow the processor.
fn kept(value: f64) -> f64 {
    if value.abs() < 1e-20 { 0.0 } else { value }
}

struct Line {
    buffer: Vec<f64>,
    at: usize,
}

impl Line {
    fn new(rate: u32, seconds: f64) -> Self {
        Self {
            buffer: vec![0.0; ((rate as f64 * seconds) as usize).max(1)],
            at: 0,
        }
    }

    /// What went in one length ago.
    fn read(&self) -> f64 {
        self.buffer[self.at]
    }

    fn write(&mut self, value: f64) {
        self.buffer[self.at] = kept(value);
        self.at = (self.at + 1) % self.buffer.len();
    }
}

struct Comb {
    line: Line,
    low: f64,
}

/// What the settings come to: each comb's feedback, and the echo's level.
#[derive(Clone, Copy)]
struct Design {
    feedback: [f32; 4],
    wet: f32,
}

fn design(room: f32) -> Design {
    let share = (room / 100.0) as f64;
    let decay = DECAY_SECONDS[0] + (DECAY_SECONDS[1] - DECAY_SECONDS[0]) * share;
    let feedback = COMBS.map(|seconds| 10f64.powf(-3.0 * seconds / decay));
    // The longer the echo lasts, the more it adds up to: level it out.
    let energy: f64 = feedback.iter().map(|g| 1.0 / (1.0 - g * g)).sum();
    Design {
        feedback: feedback.map(|g| g as f32),
        wet: (MOST_WET * share / energy.sqrt()) as f32,
    }
}

pub(crate) struct Room {
    controls: Arc<Controls>,
    combs: [Comb; 4],
    allpasses: [Line; 2],
    target: Design,
    feedback: [Ramp; 4],
    wet: Ramp,
}

impl Room {
    pub fn new(rate: u32, controls: Arc<Controls>) -> Self {
        let target = settings(&controls);
        let ramp = |value| Ramp::new(value, rate, EASE_SECONDS);
        Self {
            combs: COMBS.map(|seconds| Comb {
                line: Line::new(rate, seconds),
                low: 0.0,
            }),
            allpasses: ALLPASSES.map(|seconds| Line::new(rate, seconds)),
            feedback: target.feedback.map(ramp),
            wet: ramp(target.wet),
            target,
            controls,
        }
    }

    /// Takes up the settings as they stand; called once a block.
    pub fn update(&mut self) {
        self.target = settings(&self.controls);
    }

    pub fn process(&mut self, sample: f32) -> f32 {
        let input = sample as f64;
        let mut echo = 0.0;
        for (i, comb) in self.combs.iter_mut().enumerate() {
            let out = comb.line.read();
            comb.low = kept(out + (comb.low - out) * DAMPING);
            let feedback = self.feedback[i].next(self.target.feedback[i]) as f64;
            comb.line.write(input + comb.low * feedback);
            echo += out;
        }
        for line in &mut self.allpasses {
            let held = line.read();
            let out = held - 0.5 * echo;
            line.write(echo + 0.5 * out);
            echo = out;
        }
        sample + (echo * self.wet.next(self.target.wet) as f64) as f32
    }
}

fn settings(controls: &Controls) -> Design {
    let mut design = design(controls.room.get());
    if controls.voice_off() {
        design.wet = 0.0;
    }
    design
}
