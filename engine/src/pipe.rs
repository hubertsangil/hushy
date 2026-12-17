//! Carries audio from the capture callback to the playback callback.
//! Audio is mono in between: input channels are averaged, output channels get copies.
//! Input gain, noise cancellation, the equalizer, the gate and room run on the
//! capture side, in that order, unless bypassed.
//! Mute comes last, on the playback side, so that nothing gets past it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::controls::{Controls, Ramp, Value};
use crate::drift::DriftReader;
use crate::eq::Equalizer;
use crate::gate::NoiseGate;
use crate::meters::Levels;
use crate::noise::{DELAY_SECONDS, NoiseFilter};
use crate::room::Room;
use crate::{CaptureFn, PlaybackFn};

/// How long muting takes, and a new gain: long enough not to click.
const MUTE_SECONDS: f32 = 0.005;
const GAIN_SECONDS: f32 = 0.02;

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
    let mut filter = NoiseFilter::new(rate, controls.clone(), levels.clone());
    let mut eq = Equalizer::new(rate, controls.clone());
    let mut gate = NoiseGate::new(rate, controls.clone(), levels.clone());
    let mut room = Room::new(rate, controls.clone());
    let volume = |muted: bool| if muted { 0.0 } else { 1.0 };
    let started_muted = controls.mute.load(Ordering::Relaxed);
    let mut fader = Ramp::new(volume(started_muted), rate, MUTE_SECONDS);
    let target_gain = |c: &Controls| {
        if c.bypass.load(Ordering::Relaxed) {
            1.0
        } else {
            c.gain.get()
        }
    };
    let mut gain = Ramp::new(target_gain(&controls), rate, GAIN_SECONDS);
    // How long the last capture block was, for the latency.
    let captured = Arc::new(Value::default());
    let block = captured.clone();
    let settings = controls.clone();

    let input_levels = levels.clone();

    let capture = Box::new(move |data: &[f32], channels: usize| {
        input_levels.input.add(data);
        let target = target_gain(&settings);
        let mut loudest = 0.0_f32;
        eq.update();
        gate.update();
        room.update();
        for frame in data.chunks_exact(channels) {
            let mono = frame.iter().sum::<f32>() / channels as f32 * gain.next(target);
            loudest = loudest.max(mono.abs());
            // Full only if playback stalled; dropping the sample is all we can do.
            filter.push(mono, &mut |s| {
                let _ = producer.push(room.process(gate.process(eq.process(s))));
            });
        }
        input_levels.gained.raise(loudest);
        block.set((data.len() / channels) as f32);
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
        if !primed && consumer.slots() >= frames + cushion {
            // What queued up while waiting would stay as delay: start from the newest.
            let excess = consumer.slots() - frames - cushion;
            if let Ok(chunk) = consumer.read_chunk(excess) {
                chunk.commit_all();
            }
            primed = true;
        }
        let step = if primed {
            drift.step(consumer.slots(), frames)
        } else {
            1.0
        };
        let mute = controls.mute.load(Ordering::Relaxed);
        let waiting = consumer.slots();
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
            // Gain can push past full scale, which devices cannot play.
            let sample = sample.unwrap_or(0.0).clamp(-1.0, 1.0);
            frame.fill(sample * fader.next(volume(mute)));
        }
        levels.output.add(data);
        if primed {
            // Gathering a capture block, waiting in the buffer, filling a playback block.
            let samples = captured.get() + waiting as f32;
            let cleaning =
                controls.noise.load(Ordering::Relaxed) && !controls.bypass.load(Ordering::Relaxed);
            let seconds = samples / rate as f32 + if cleaning { DELAY_SECONDS } else { 0.0 };
            levels.latency_ms.set(seconds * 1000.0);
        }
    });

    (capture, playback)
}
