//! The test clip: the microphone recorded raw and as apps hear it, side by side,
//! for the user to play back and compare.
//!
//! The audio threads never allocate, free or wait. The engine makes a [`Take`]
//! and hands it to the capture callback through a ring; the callback writes into
//! it and hands it back through another ring when it is done, so that the
//! engine, not the audio thread, is the last to let go of it. Samples are
//! atomics, so the engine and a playing clip read them while they are written.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use crate::PlaybackFn;
use crate::controls::Ramp;

/// The longest a clip can be.
pub(crate) const MAX_SECONDS: u32 = 30;
/// How many bars the waveform has.
pub(crate) const BARS: usize = 100;
/// Takes on their way to or from the capture callback at one time.
const IN_FLIGHT: usize = 8;
/// How long switching between raw and processed fades, so it does not click.
const SWITCH_SECONDS: f32 = 0.005;

/// Mono samples, written by one thread and read by any.
struct Track {
    samples: Box<[AtomicU32]>,
    len: AtomicUsize,
}

impl Track {
    fn new(capacity: usize) -> Self {
        Self {
            samples: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            len: AtomicUsize::new(0),
        }
    }

    /// Only the capture callback writes.
    fn push(&self, sample: f32) {
        let len = self.len.load(Ordering::Relaxed);
        if let Some(slot) = self.samples.get(len) {
            slot.store(sample.to_bits(), Ordering::Relaxed);
            self.len.store(len + 1, Ordering::Release);
        }
    }

    fn len(&self) -> usize {
        self.len.load(Ordering::Acquire)
    }

    fn full(&self) -> bool {
        self.len() == self.samples.len()
    }

    fn get(&self, index: usize) -> f32 {
        self.samples
            .get(index)
            .map_or(0.0, |s| f32::from_bits(s.load(Ordering::Relaxed)))
    }

    fn clear(&self) {
        self.len.store(0, Ordering::Release);
        for sample in &self.samples {
            sample.store(0, Ordering::Relaxed);
        }
    }

    /// The loudest sample of each of `bars` equal parts of the first `span` samples.
    fn peaks(&self, span: usize, bars: usize) -> Vec<f32> {
        let len = self.len();
        (0..bars)
            .map(|bar| {
                let start = bar * span / bars;
                let end = ((bar + 1) * span / bars).min(len);
                (start..end).fold(0.0, |peak: f32, i| peak.max(self.get(i).abs()))
            })
            .collect()
    }
}

/// One recording.
pub(crate) struct Take {
    pub rate: u32,
    raw: Track,
    processed: Track,
    /// Set by the engine to end the recording.
    stopped: AtomicBool,
}

impl Take {
    pub fn new(rate: u32) -> Self {
        let capacity = (rate * MAX_SECONDS) as usize;
        Self {
            rate,
            raw: Track::new(capacity),
            processed: Track::new(capacity),
            stopped: AtomicBool::new(false),
        }
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn recording(&self) -> bool {
        !self.stopped.load(Ordering::Relaxed) && !self.raw.full()
    }

    /// Frames recorded, counted on the raw track: the processed one can trail it
    /// by the delay of noise cancellation.
    pub fn frames(&self) -> usize {
        self.raw.len()
    }

    /// Wipes the sound at once, whoever still holds the take.
    pub fn clear(&self) {
        self.stop();
        self.raw.clear();
        self.processed.clear();
    }

    /// The waveform of one track: across the whole clip once recorded, and
    /// across the longest clip while recording, so that it fills as it grows.
    pub fn peaks(&self, processed: bool) -> Vec<f32> {
        let span = if self.recording() {
            (self.rate * MAX_SECONDS) as usize
        } else {
            self.frames()
        };
        let track = if processed {
            &self.processed
        } else {
            &self.raw
        };
        track.peaks(span, BARS)
    }
}

/// The capture callback's end: takes new recordings and writes into the one
/// in progress.
pub(crate) struct Recorder {
    inbox: rtrb::Consumer<Arc<Take>>,
    done: rtrb::Producer<Arc<Take>>,
    take: Option<Arc<Take>>,
}

/// The engine's end of a [`Recorder`].
pub(crate) struct Handle {
    inbox: rtrb::Producer<Arc<Take>>,
    done: rtrb::Consumer<Arc<Take>>,
    /// Takes handed over and not yet back.
    out: usize,
}

pub(crate) fn recorder() -> (Handle, Recorder) {
    let (inbox, inbox_end) = rtrb::RingBuffer::new(IN_FLIGHT);
    let (done_end, done) = rtrb::RingBuffer::new(IN_FLIGHT);
    let handle = Handle {
        inbox,
        done,
        out: 0,
    };
    let recorder = Recorder {
        inbox: inbox_end,
        done: done_end,
        take: None,
    };
    (handle, recorder)
}

impl Handle {
    /// Gives the capture callback a take to record into. Fails only if the
    /// callback has stopped taking them.
    pub fn send(&mut self, take: Arc<Take>) -> Result<(), ()> {
        self.collect();
        // Every take sent can come back at once, so the way back never fills.
        if self.out == IN_FLIGHT {
            return Err(());
        }
        self.inbox.push(take).map_err(drop)?;
        self.out += 1;
        Ok(())
    }

    /// Lets go of the takes the capture callback is done with.
    pub fn collect(&mut self) {
        while self.done.pop().is_ok() {
            self.out -= 1;
        }
    }
}

impl Recorder {
    /// Called at the start of each capture block.
    pub fn begin(&mut self) {
        if let Ok(take) = self.inbox.pop() {
            self.finish();
            self.take = Some(take);
        }
        if self.take.as_ref().is_some_and(|take| !take.recording()) {
            self.finish();
        }
    }

    /// Hands the take back, never freeing it here.
    fn finish(&mut self) {
        if let Some(take) = self.take.take() {
            // There is room for every take the engine sent.
            let _ = self.done.push(take);
        }
    }

    pub fn raw(&self, sample: f32) {
        if let Some(take) = &self.take {
            take.raw.push(sample);
        }
    }

    pub fn processed(&self, sample: f32) {
        if let Some(take) = &self.take {
            take.processed.push(sample);
        }
    }
}

/// What a playing clip shares with the engine.
pub(crate) struct Playing {
    pub processed: AtomicBool,
    /// Frames played so far.
    pub position: AtomicUsize,
    /// Frames to play: the take's length when playback started. A capture
    /// block still running when the recording stopped can add a few more,
    /// which are left out.
    pub end: usize,
}

impl Playing {
    pub fn new(processed: bool, end: usize) -> Self {
        Self {
            processed: AtomicBool::new(processed),
            position: AtomicUsize::new(0),
            end,
        }
    }

    pub fn position(&self) -> usize {
        self.position.load(Ordering::Relaxed).min(self.end)
    }

    pub fn done(&self) -> bool {
        self.position.load(Ordering::Relaxed) >= self.end
    }
}

/// Plays a take from its start, on every channel.
pub(crate) fn player(take: Arc<Take>, playing: Arc<Playing>) -> PlaybackFn {
    let to = |processed: bool| if processed { 1.0 } else { 0.0 };
    let start = to(playing.processed.load(Ordering::Relaxed));
    let mut mix = Ramp::new(start, take.rate, SWITCH_SECONDS);
    let end = playing.end;
    Box::new(move |data: &mut [f32], channels: usize| {
        let target = to(playing.processed.load(Ordering::Relaxed));
        let mut position = playing.position.load(Ordering::Relaxed);
        for frame in data.chunks_exact_mut(channels) {
            let sample = if position < end {
                let processed = mix.next(target);
                let raw = take.raw.get(position) * (1.0 - processed);
                position += 1;
                raw + take.processed.get(position - 1) * processed
            } else {
                0.0
            };
            frame.fill(sample.clamp(-1.0, 1.0));
        }
        playing.position.store(position, Ordering::Relaxed);
    })
}
