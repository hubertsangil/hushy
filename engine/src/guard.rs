//! Keeps a panic in the audio callbacks from taking the app down, and reports it
//! so that the engine can start the audio again.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{CaptureFn, PlaybackFn};

/// After either callback panics, `panicked` is set and both fall silent: what
/// they were working on may be left half changed.
pub(crate) fn guard(
    mut on_audio: CaptureFn,
    mut fill: PlaybackFn,
    panicked: Arc<AtomicBool>,
) -> (CaptureFn, PlaybackFn) {
    let flag = panicked.clone();
    let capture = Box::new(move |data: &[f32], channels: usize| {
        if !flag.load(Ordering::Relaxed)
            && catch_unwind(AssertUnwindSafe(|| on_audio(data, channels))).is_err()
        {
            flag.store(true, Ordering::Relaxed);
        }
    });
    let playback = Box::new(move |data: &mut [f32], channels: usize| {
        if !panicked.load(Ordering::Relaxed) {
            if catch_unwind(AssertUnwindSafe(|| fill(data, channels))).is_ok() {
                return;
            }
            panicked.store(true, Ordering::Relaxed);
        }
        data.fill(0.0);
    });
    (capture, playback)
}
