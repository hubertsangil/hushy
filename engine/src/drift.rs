//! The microphone and the output run on separate clocks, so audio slowly piles up
//! or runs short between them. Playing it very slightly faster or slower keeps the
//! amount waiting steady.

use rtrb::Consumer;

/// The most the speed may change: far more than clocks differ, too little to hear.
const LIMIT: f64 = 0.005;

pub(crate) struct DriftReader {
    /// Samples to have waiting beyond the block being played.
    cushion: f64,
    /// How far what is waiting is from that, averaged over uneven callbacks.
    error: f64,
    /// Seconds of audio per sample.
    period: f64,
    /// Where the next sample falls between the two oldest waiting ones.
    position: f64,
}

impl DriftReader {
    pub fn new(rate: u32, cushion: usize) -> Self {
        Self {
            cushion: cushion as f64,
            error: 0.0,
            period: 1.0 / rate as f64,
            position: 0.0,
        }
    }

    /// Forgets what was measured, after a gap or a skip.
    pub fn reset(&mut self) {
        self.error = 0.0;
        self.position = 0.0;
    }

    /// Input samples to use per sample played, for the next block of `frames`.
    pub fn step(&mut self, waiting: usize, frames: usize) -> f64 {
        // Averaged over about a quarter of a second.
        let weight = (frames as f64 * self.period * 4.0).min(1.0);
        self.error += (waiting as f64 - frames as f64 - self.cushion - self.error) * weight;
        // Callbacks never line up exactly; only a lasting difference is drift.
        let slack = self.cushion / 2.0;
        let excess = self.error - self.error.clamp(-slack, slack);
        1.0 + (excess / self.cushion * LIMIT).clamp(-LIMIT, LIMIT)
    }

    /// The next sample to play, or `None` if the input has run out.
    pub fn next(&mut self, samples: &mut Consumer<f32>, step: f64) -> Option<f32> {
        let waiting = samples.slots();
        let needed = if self.position == 0.0 { 1 } else { 2 };
        if waiting < needed {
            return None;
        }
        let chunk = samples.read_chunk(waiting.min(2)).ok()?;
        let held = chunk.len();
        let (first, second) = chunk.as_slices();
        let mut two = first.iter().chain(second).copied();
        let from = two.next()?;
        let to = two.next().unwrap_or(from);
        let value = from + (to - from) * self.position as f32;
        self.position += step;
        let used = (self.position as usize).min(held);
        self.position -= used as f64;
        chunk.commit(used);
        Some(value)
    }
}
