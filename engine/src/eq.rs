//! The equalizer: five bands in a row, each a state variable filter (Andrew
//! Simper's, "Cytomic SVF"). It stays stable while its settings move, and adds
//! no delay, so changes can be eased in sample by sample.

use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::controls::{Controls, Ramp, Value};

pub(crate) const BANDS: usize = 5;
/// The pad's tone is three more filters, after the bands.
pub(crate) const TONES: usize = 3;
/// How long a new setting takes to arrive.
const EASE_SECONDS: f32 = 0.02;
/// The curve runs from 20 Hz to 20 kHz, evenly spaced in pitch.
const CURVE_POINTS: usize = 241;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterType {
    #[default]
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

const TYPES: [FilterType; 5] = [
    FilterType::Peak,
    FilterType::LowShelf,
    FilterType::HighShelf,
    FilterType::LowPass,
    FilterType::HighPass,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Band {
    pub kind: FilterType,
    /// In Hz, 20 to 20 000.
    pub frequency: f32,
    /// -12 to +12, the height of the graph. The pass filters ignore it.
    pub gain_db: f32,
    /// 0.1 to 10.
    pub q: f32,
}

impl Band {
    pub(crate) fn in_range(self) -> Self {
        Self {
            kind: self.kind,
            frequency: self.frequency.clamp(20.0, 20_000.0),
            gain_db: self.gain_db.clamp(-12.0, 12.0),
            q: self.q.clamp(0.1, 10.0),
        }
    }
}

/// Flat until the user moves them.
pub(crate) fn default_bands() -> [Band; BANDS] {
    use FilterType::{HighShelf, LowShelf, Peak};
    [
        (LowShelf, 100.0, 0.71),
        (Peak, 250.0, 1.0),
        (Peak, 1000.0, 1.0),
        (Peak, 4000.0, 1.0),
        (HighShelf, 8000.0, 0.71),
    ]
    .map(|(kind, frequency, q)| Band {
        kind,
        frequency,
        gain_db: 0.0,
        q,
    })
}

/// The voice pad's tone, -100 (warm) to 100 (bright), as filters of their own, so
/// that it never changes the bands. Their gains grow in a straight line from 0.
pub(crate) fn tone_bands(tone: f32) -> [Band; TONES] {
    use FilterType::{HighShelf, LowShelf, Peak};
    // Each filter's gain at full warm and at full bright.
    [
        (LowShelf, 300.0, 0.71, 6.0, -9.0),
        (Peak, 3000.0, 0.7, -6.0, 8.0),
        (HighShelf, 5000.0, 0.71, -10.0, 10.0),
    ]
    .map(|(kind, frequency, q, warm, bright)| Band {
        kind,
        frequency,
        gain_db: tone.abs() / 100.0 * if tone < 0.0 { warm } else { bright },
        q,
    })
}

/// One band, as shared with the audio callbacks.
#[derive(Default)]
pub(crate) struct BandControls {
    kind: AtomicU32,
    frequency: Value,
    gain_db: Value,
    q: Value,
}

impl BandControls {
    pub fn set(&self, band: Band) {
        self.kind.store(band.kind as u32, Ordering::Relaxed);
        self.frequency.set(band.frequency);
        self.gain_db.set(band.gain_db);
        self.q.set(band.q);
    }

    fn get(&self) -> Band {
        Band {
            kind: TYPES[self.kind.load(Ordering::Relaxed) as usize],
            frequency: self.frequency.get(),
            gain_db: self.gain_db.get(),
            q: self.q.get(),
        }
    }
}

/// What a filter computes with: `g` places it in frequency, `k` is its damping,
/// and `m` mixes its input, band pass and low pass into what comes out.
#[derive(Clone, Copy)]
struct Design {
    g: f32,
    k: f32,
    m: [f32; 3],
}

/// Passes the input through untouched.
const FLAT: [f32; 3] = [1.0, 0.0, 0.0];

fn design(band: Band, rate: u32) -> Design {
    // A filter cannot sit at or above half the sample rate.
    let frequency = (band.frequency as f64).min(rate as f64 * 0.45);
    let g = (PI * frequency / rate as f64).tan() as f32;
    let k = 1.0 / band.q;
    let a = 10f32.powf(band.gain_db / 40.0);
    let (g, k, m) = match band.kind {
        FilterType::Peak => (g, k / a, [1.0, k / a * (a * a - 1.0), 0.0]),
        FilterType::LowShelf => (g / a.sqrt(), k, [1.0, k * (a - 1.0), a * a - 1.0]),
        FilterType::HighShelf => (g * a.sqrt(), k, [a * a, k * (1.0 - a) * a, 1.0 - a * a]),
        FilterType::LowPass => (g, k, [0.0, 0.0, 1.0]),
        FilterType::HighPass => (g, k, [1.0, -k, -1.0]),
    };
    Design { g, k, m }
}

struct Filter {
    /// Where `g`, `k` and `m` are heading, and how far each has got.
    target: Design,
    g: Ramp,
    k: Ramp,
    m: [Ramp; 3],
    /// What the filter remembers of the signal.
    state: [f64; 2],
}

impl Filter {
    fn new(design: Design, rate: u32) -> Self {
        let ramp = |value| Ramp::new(value, rate, EASE_SECONDS);
        Self {
            target: design,
            g: ramp(design.g),
            k: ramp(design.k),
            m: design.m.map(ramp),
            state: [0.0; 2],
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let g = self.g.next(self.target.g) as f64;
        let k = self.k.next(self.target.k) as f64;
        let [m0, m1, m2] = std::array::from_fn(|i| self.m[i].next(self.target.m[i]) as f64);
        let [one, two] = self.state;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let v3 = input - two;
        let band = a1 * one + a2 * v3;
        let low = two + a2 * one + g * a2 * v3;
        // Silence must not leave numbers so small that they slow the processor.
        let kept = |v: f64| if v.abs() < 1e-20 { 0.0 } else { v };
        self.state = [kept(2.0 * band - one), kept(2.0 * low - two)];
        m0 * input + m1 * band + m2 * low
    }
}

pub(crate) struct Equalizer {
    controls: Arc<Controls>,
    rate: u32,
    filters: [Filter; BANDS + TONES],
}

impl Equalizer {
    pub fn new(rate: u32, controls: Arc<Controls>) -> Self {
        let filters = targets(&controls, rate).map(|design| Filter::new(design, rate));
        Self {
            controls,
            rate,
            filters,
        }
    }

    /// Takes up the settings as they stand; called once a block.
    pub fn update(&mut self) {
        let targets = targets(&self.controls, self.rate);
        for (filter, target) in self.filters.iter_mut().zip(targets) {
            filter.target = target;
        }
    }

    pub fn process(&mut self, sample: f32) -> f32 {
        self.filters
            .iter_mut()
            .fold(sample as f64, |s, filter| filter.process(s)) as f32
    }
}

fn targets(controls: &Controls, rate: u32) -> [Design; BANDS + TONES] {
    let tones = tone_bands(controls.tone.get());
    let off = controls.voice_off();
    std::array::from_fn(|i| {
        let band = match i.checked_sub(BANDS) {
            Some(tone) => tones[tone],
            None => controls.eq[i].get(),
        };
        let mut design = design(band, rate);
        if off {
            design.m = FLAT;
        }
        design
    })
}

/// What these filters together do to each frequency of the curve, in dB.
pub(crate) fn curve(bands: &[Band], rate: u32) -> Vec<f32> {
    let designs: Vec<Design> = bands.iter().map(|&band| design(band, rate)).collect();
    (0..CURVE_POINTS)
        .map(|point| {
            let frequency = 20.0 * 1000f64.powf(point as f64 / (CURVE_POINTS - 1) as f64);
            let warped = (PI * frequency.min(rate as f64 * 0.499) / rate as f64).tan();
            designs.iter().map(|d| gain_db(d, warped)).sum::<f64>() as f32
        })
        .collect()
}

/// One filter's gain at a frequency, given as `tan(pi * frequency / rate)`.
fn gain_db(design: &Design, warped: f64) -> f64 {
    let x = warped / design.g as f64;
    let k = design.k as f64;
    let [m0, m1, m2] = design.m.map(f64::from);
    let real = m0 * (1.0 - x * x) + m2;
    let imaginary = x * (m0 * k + m1);
    let power =
        (real * real + imaginary * imaginary) / ((1.0 - x * x) * (1.0 - x * x) + k * k * x * x);
    // A pass filter goes to nothing; the curve only needs to leave the graph.
    10.0 * power.max(1e-12).log10()
}
