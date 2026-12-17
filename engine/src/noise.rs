//! Noise cancellation: RNNoise, which only works on 48 kHz audio in 10 ms frames.
//! Microphones at other rates are converted to 48 kHz and back around it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use nnnoiseless::DenoiseState;

use crate::controls::Controls;

/// The only rate RNNoise works at.
pub(crate) const RNNOISE_RATE: u32 = 48_000;
const FRAME: usize = DenoiseState::FRAME_SIZE;
/// RNNoise expects samples on the 16-bit scale.
const SCALE: f32 = 32_768.0;

/// Cleans mono audio sample by sample. Reads its switches on every sample, so
/// noise cancellation and bypass take effect without reopening the devices.
pub(crate) struct NoiseFilter {
    controls: Arc<Controls>,
    was_on: bool,
    denoise: Box<DenoiseState<'static>>,
    /// Converts to 48 kHz and back; `None` when the microphone is already at 48 kHz.
    convert: Option<(Resampler, Resampler)>,
    input: Vec<f32>,
    output: Vec<f32>,
}

impl NoiseFilter {
    pub fn new(rate: u32, controls: Arc<Controls>) -> Self {
        let convert = (rate != RNNOISE_RATE).then(|| {
            (
                Resampler::new(rate, RNNOISE_RATE),
                Resampler::new(RNNOISE_RATE, rate),
            )
        });
        Self {
            controls,
            was_on: false,
            denoise: DenoiseState::new(),
            convert,
            input: Vec::with_capacity(FRAME),
            output: vec![0.0; FRAME],
        }
    }

    /// Takes one sample at the microphone's rate and hands `emit` whatever is
    /// ready, also at the microphone's rate. While on, audio comes out a frame at a time.
    pub fn push(&mut self, sample: f32, emit: &mut impl FnMut(f32)) {
        let on = self.controls.noise.load(Ordering::Relaxed)
            && !self.controls.bypass.load(Ordering::Relaxed);
        if on != self.was_on {
            self.was_on = on;
            // A part frame from before the switch would play late.
            self.input.clear();
        }
        if !on {
            emit(sample);
            return;
        }
        let Self {
            denoise,
            convert,
            input,
            output,
            ..
        } = self;
        let mut frame_done = |s: f32, denoise: &mut DenoiseState, out: &mut dyn FnMut(f32)| {
            input.push(s * SCALE);
            if input.len() == FRAME {
                denoise.process_frame(output, input);
                input.clear();
                for &o in output.iter() {
                    out(o / SCALE);
                }
            }
        };
        match convert {
            None => frame_done(sample, denoise, emit),
            Some((up, down)) => up.push(sample, &mut |s| {
                frame_done(s, denoise, &mut |o| down.push(o, &mut *emit));
            }),
        }
    }
}

/// Changes the sample rate of a stream by linear interpolation: cheap, with no
/// delay beyond one sample, and clean enough for a voice.
pub(crate) struct Resampler {
    /// Input samples per output sample.
    step: f64,
    /// Where the next output falls, counted from `previous` (0) towards the newest input (1).
    position: f64,
    previous: f32,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Self {
            step: from as f64 / to as f64,
            position: 0.0,
            previous: 0.0,
        }
    }

    pub fn push(&mut self, sample: f32, emit: &mut dyn FnMut(f32)) {
        while self.position < 1.0 {
            let t = self.position as f32;
            emit(self.previous + (sample - self.previous) * t);
            self.position += self.step;
        }
        self.position -= 1.0;
        self.previous = sample;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resample(from: u32, to: u32, input: &[f32]) -> Vec<f32> {
        let mut resampler = Resampler::new(from, to);
        let mut out = Vec::new();
        for &s in input {
            resampler.push(s, &mut |o| out.push(o));
        }
        out
    }

    #[test]
    fn one_second_at_44_1_khz_becomes_one_second_at_48_khz() {
        let out = resample(44_100, 48_000, &vec![0.5; 44_100]);
        assert!(out.len().abs_diff(48_000) <= 1, "{} samples", out.len());
    }

    #[test]
    fn converting_up_and_back_down_keeps_a_slow_signal() {
        let input: Vec<f32> = (0..4410)
            .map(|n| (n as f32 * 2.0 * std::f32::consts::PI * 200.0 / 44_100.0).sin())
            .collect();
        let back = resample(48_000, 44_100, &resample(44_100, 48_000, &input));
        // Each conversion delays by up to one sample.
        let worst = input[10..4000]
            .iter()
            .zip(&back[12..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(worst < 0.06, "differs by {worst}");
    }
}
