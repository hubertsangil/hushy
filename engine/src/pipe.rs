//! Carries audio from the capture callback to the playback callback.
//! Audio is mono in between: input channels are averaged, output channels get copies.
//! Noise cancellation runs on the capture side, when `noise` is on.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::noise::NoiseFilter;
use crate::{CaptureFn, PlaybackFn};

pub(crate) fn pipe(rate: u32, noise: Arc<AtomicBool>) -> (CaptureFn, PlaybackFn) {
    let (mut producer, mut consumer) = rtrb::RingBuffer::<f32>::new(rate as usize);
    // Held back beyond each block, to absorb uneven callback timing.
    let cushion = rate as usize / 100;
    let mut primed = false;
    let mut filter = NoiseFilter::new(rate, noise);

    let capture = Box::new(move |data: &[f32], channels: usize| {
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
        }
        primed |= consumer.slots() >= frames + cushion;
        for frame in data.chunks_exact_mut(channels) {
            let sample = if primed { consumer.pop().ok() } else { None };
            primed &= sample.is_some();
            frame.fill(sample.unwrap_or(0.0));
        }
    });

    (capture, playback)
}
