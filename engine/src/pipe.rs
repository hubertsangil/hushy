//! Carries audio from the capture callback to the playback callback.
//! Audio is mono in between: input channels are averaged, output channels get copies.
//! Noise cancellation runs on the capture side, unless bypassed. Mute comes last,
//! on the playback side, so that nothing gets past it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::controls::{Controls, Fader};
use crate::drift::DriftReader;
use crate::meters::Levels;
use crate::noise::NoiseFilter;
use crate::{CaptureFn, PlaybackFn};

pub(crate) fn pipe(
    rate: u32,
    controls: Arc<Controls>,
    levels: Arc<Levels>,
) -> (CaptureFn, PlaybackFn) {
    let (mut producer, mut consumer) = rtrb::RingBuffer::<f32>::new(rate as usize);
    // Held back beyond each block, to absorb uneven callback timing.
    let cushion = rate as usize / 100;
    let mut primed = false;
    let mut drift = DriftReader::new(rate, cushion);
    let mut filter = NoiseFilter::new(rate, controls.clone());
    let mut fader = Fader::new(rate, controls.mute.load(Ordering::Relaxed));

    let input_levels = levels.clone();

    let capture = Box::new(move |data: &[f32], channels: usize| {
        input_levels.input.add(data);
        for frame in data.chunks_exact(channels) {
            let mono = frame.iter().sum::<f32>() / channels as f32;
            // Full only if playback stalled; dropping the sample is all we can do.
            filter.push(mono, &mut |s| {
                let _ = producer.push(s);
            });
        }
    });

    let playback = Box::new(move |data: &mut [f32], channels: usize| {
        let frames = data.len() / channels;
        // Latency must not pile up: skip ahead if input has run well past output.
        if consumer.slots() > frames + 5 * cushion {
            let excess = consumer.slots() - frames - cushion;
            if let Ok(chunk) = consumer.read_chunk(excess) {
                chunk.commit_all();
            }
            drift.reset();
        }
        primed |= consumer.slots() >= frames + cushion;
        let step = if primed {
            drift.step(consumer.slots(), frames)
        } else {
            1.0
        };
        let mute = controls.mute.load(Ordering::Relaxed);
        for frame in data.chunks_exact_mut(channels) {
            let sample = if primed {
                drift.next(&mut consumer, step)
            } else {
                None
            };
            if primed && sample.is_none() {
                primed = false;
                drift.reset();
            }
            frame.fill(sample.unwrap_or(0.0) * fader.next(mute));
        }
        levels.output.add(data);
    });

    (capture, playback)
}
