//! The equalizer: what it does to each frequency, and how it takes changes.

mod support;

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use hushy_engine::{Band, Command, Engine, FilterType};
use support::*;

fn setup() -> (FakeDevices, tempfile::TempDir, Engine) {
    setup_at(RATE)
}

/// An engine passing `usb`, at `rate`, to `speakers`, without noise cancellation.
fn setup_at(rate: u32) -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    fake.set_rate("usb", rate);
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine.send(Command::SetNoise(false));
    (fake, settings, engine)
}

/// What the speakers play while the microphone delivers `signal`.
fn play(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("speakers", 1), signal)
}

fn band(kind: FilterType, frequency: f32, gain_db: f32, q: f32) -> Band {
    Band {
        kind,
        frequency,
        gain_db,
        q,
    }
}

fn set(engine: &mut Engine, index: usize, band: Band) {
    engine.send(Command::SetBand { index, band });
}

fn sine(frequency: f32, rate: u32, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|n| 0.1 * (TAU * frequency * n as f32 / rate as f32).sin())
        .collect()
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// How much louder, in dB, a tone comes out than it went in.
fn response_at(fake: &FakeDevices, rate: u32, frequency: f32) -> f32 {
    let tone = sine(frequency, rate, rate as usize);
    let heard = play(fake, &tone);
    // The second half, once the filters have settled.
    let half = tone.len() / 2;
    20.0 * (rms(&heard[half..]) / rms(&tone[half..])).log10()
}

/// The response with only this band away from flat.
fn response(shape: Band, frequency: f32) -> f32 {
    let (fake, _settings, mut engine) = setup();
    set(&mut engine, 2, shape);
    response_at(&fake, RATE, frequency)
}

fn largest_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

#[track_caller]
fn assert_close(read: f32, expected: f32, within: f32) {
    assert!(
        (read - expected).abs() <= within,
        "read {read}, expected {expected}"
    );
}

#[test]
fn there_are_five_bands_and_at_first_they_change_nothing() {
    let (fake, _settings, engine) = setup();
    let state = engine.state();
    let signal = ramp(BLOCK * 20);

    let heard = play(&fake, &signal);

    assert!(state.eq_on);
    assert_eq!(state.eq.len(), 5);
    assert!(state.eq.iter().all(|b| b.gain_db == 0.0));
    let (delay, audio) = after_silence(&heard);
    assert_eq!(audio, &signal[..signal.len() - delay]);
}

#[test]
fn a_peak_band_raises_or_cuts_its_frequency_and_leaves_distant_ones() {
    for db in [12.0, -12.0] {
        let shape = band(FilterType::Peak, 1000.0, db, 1.0);

        assert_close(response(shape, 1000.0), db, 0.1);
        assert_close(response(shape, 50.0), 0.0, 0.2);
        assert_close(response(shape, 16_000.0), 0.0, 0.2);
    }
}

#[test]
fn a_higher_q_makes_a_narrower_peak() {
    let off_centre = |q| response(band(FilterType::Peak, 1000.0, 12.0, q), 2000.0);

    assert!(off_centre(0.5) > 6.0);
    assert!(off_centre(8.0) < 1.0);
}

#[test]
fn a_low_shelf_moves_everything_below_its_frequency() {
    let shape = band(FilterType::LowShelf, 500.0, 12.0, 0.71);

    assert_close(response(shape, 30.0), 12.0, 0.2);
    assert_close(response(shape, 500.0), 6.0, 0.2);
    assert_close(response(shape, 10_000.0), 0.0, 0.2);
}

#[test]
fn a_high_shelf_moves_everything_above_its_frequency() {
    let shape = band(FilterType::HighShelf, 2000.0, -12.0, 0.71);

    assert_close(response(shape, 16_000.0), -12.0, 0.2);
    assert_close(response(shape, 2000.0), -6.0, 0.2);
    assert_close(response(shape, 100.0), 0.0, 0.2);
}

#[test]
fn a_low_pass_cuts_above_its_frequency() {
    // Gain has no meaning for a pass filter.
    let shape = band(FilterType::LowPass, 1000.0, 12.0, FRAC_1_SQRT_2);

    assert_close(response(shape, 100.0), 0.0, 0.1);
    assert_close(response(shape, 1000.0), -3.0, 0.1);
    assert!(response(shape, 8000.0) < -35.0);
}

#[test]
fn a_high_pass_cuts_below_its_frequency() {
    let shape = band(FilterType::HighPass, 1000.0, 12.0, FRAC_1_SQRT_2);

    assert_close(response(shape, 10_000.0), 0.0, 0.1);
    assert_close(response(shape, 1000.0), -3.0, 0.1);
    assert!(response(shape, 125.0) < -35.0);
}

#[test]
fn a_band_sits_at_its_frequency_whatever_the_microphone_rate() {
    for rate in [16_000, 44_100, 96_000] {
        let (fake, _settings, mut engine) = setup_at(rate);
        set(&mut engine, 1, band(FilterType::Peak, 1000.0, 12.0, 4.0));

        assert_close(response_at(&fake, rate, 1000.0), 12.0, 0.1);
    }
}

#[test]
fn bands_add_up() {
    let (fake, _settings, mut engine) = setup();
    set(&mut engine, 1, band(FilterType::Peak, 1000.0, 6.0, 1.0));
    set(&mut engine, 3, band(FilterType::Peak, 1000.0, 3.0, 1.0));

    assert_close(response_at(&fake, RATE, 1000.0), 9.0, 0.1);
}

#[test]
fn turning_the_eq_off_passes_the_microphone_and_keeps_the_bands() {
    let (fake, _settings, mut engine) = setup();
    let shape = band(FilterType::HighPass, 1000.0, 0.0, 0.71);
    set(&mut engine, 0, shape);
    engine.send(Command::SetEqOn(false));
    play(&fake, &ramp(BLOCK * 10));

    let heard = play(&fake, &vec![0.1; BLOCK * 10]);

    assert_eq!(*heard.last().unwrap(), 0.1);
    assert!(!engine.state().eq_on);
    assert_eq!(engine.state().eq[0], shape);
}

#[test]
fn bypass_leaves_the_eq_out() {
    let (fake, _settings, mut engine) = setup();
    set(
        &mut engine,
        0,
        band(FilterType::HighPass, 1000.0, 0.0, 0.71),
    );
    engine.send(Command::SetBypass(true));
    play(&fake, &ramp(BLOCK * 10));

    let heard = play(&fake, &vec![0.1; BLOCK * 10]);

    assert_eq!(*heard.last().unwrap(), 0.1);
}

#[test]
fn changing_a_band_or_the_switch_does_not_click() {
    let (fake, _settings, mut engine) = setup();
    // A steady level: any jump shows as a step.
    let steady = vec![0.2; BLOCK * 20];
    let mut heard = play(&fake, &steady);
    let changes = [
        Command::SetBand {
            index: 0,
            band: band(FilterType::LowShelf, 200.0, 12.0, 0.71),
        },
        Command::SetBand {
            index: 0,
            band: band(FilterType::HighPass, 200.0, 12.0, 0.71),
        },
        Command::SetBand {
            index: 0,
            band: band(FilterType::LowPass, 8000.0, 0.0, 0.71),
        },
        Command::SetBand {
            index: 0,
            band: band(FilterType::Peak, 30.0, 12.0, 10.0),
        },
        Command::SetEqOn(false),
        Command::SetEqOn(true),
    ];

    for change in changes {
        engine.send(change);
        heard.extend(play(&fake, &steady));
    }

    let (_, audio) = after_silence(&heard);
    let step = largest_step(audio);
    assert!(step < 0.005, "stepped by {step}");
}

#[test]
fn the_eq_adds_no_delay() {
    let (fake, _settings, engine) = setup();
    let without = after_silence(&play(&fake, &ramp(BLOCK * 10))).0;
    drop(engine);

    let (fake, _settings, mut engine) = setup();
    set(&mut engine, 2, band(FilterType::Peak, 1000.0, 12.0, 1.0));
    let with = after_silence(&play(&fake, &ramp(BLOCK * 10))).0;

    assert_eq!(with, without);
}

#[test]
fn the_eq_works_on_the_voice_after_noise_cancellation() {
    // Silence first, so that the equalizer's glide to its new band (20 ms from the
    // first block) is over before the voice starts. The glide follows the clock, not
    // the sound, so it would meet the voice at a different place in each of the two
    // runs compared below, which play the voice 10 ms apart.
    let silence = std::iter::repeat_n(0.0, BLOCK * 10);
    let speech: Vec<f32> = silence
        .chain(
            include_bytes!("fixtures/voice.wav")[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&b| i16::from_le_bytes(b) as f32 / 65_536.0),
        )
        .collect();
    let shape = band(FilterType::HighShelf, 2000.0, 6.0, 0.71);
    let cleaned = |with_eq: bool| {
        let (fake, _settings, mut engine) = setup();
        engine.send(Command::SetNoise(true));
        if with_eq {
            set(&mut engine, 4, shape);
        }
        play(&fake, &speech)
    };
    // The same equalizer on the cleaned voice, played in as a microphone.
    let (fake, _settings, mut engine) = setup();
    set(&mut engine, 4, shape);
    let expected = play(&fake, &cleaned(false));

    let heard = cleaned(true);

    // Playing it through a second time delays it by the cushion.
    let lag = (0..BLOCK * 5)
        .find(|&lag| (0..heard.len() - lag).all(|n| (expected[n + lag] - heard[n]).abs() < 1e-4));
    assert!(
        lag.is_some(),
        "the EQ did not come after noise cancellation"
    );
}

#[test]
fn the_curve_reported_is_what_the_microphone_gets() {
    let (fake, _settings, mut engine) = setup();
    set(&mut engine, 0, band(FilterType::HighPass, 80.0, 0.0, 0.71));
    set(&mut engine, 1, band(FilterType::LowShelf, 200.0, 4.0, 0.71));
    set(&mut engine, 2, band(FilterType::Peak, 1000.0, -9.0, 3.0));
    set(
        &mut engine,
        3,
        band(FilterType::HighShelf, 6000.0, 5.0, 1.0),
    );
    set(
        &mut engine,
        4,
        band(FilterType::LowPass, 12_000.0, 0.0, 0.71),
    );

    let curve = engine.state().eq_curve;

    assert_eq!(curve.len(), 241);
    // Evenly spaced in pitch, from 20 Hz to 20 kHz.
    for point in [0, 40, 80, 136, 160, 200, 230] {
        let frequency = 20.0 * 1000f32.powf(point as f32 / 240.0);
        assert_close(curve[point], response_at(&fake, RATE, frequency), 0.3);
    }
}

#[test]
fn values_out_of_range_are_brought_into_it() {
    let (_fake, _settings, mut engine) = setup();

    set(&mut engine, 0, band(FilterType::Peak, 5.0, 99.0, 0.0));
    assert_eq!(
        engine.state().eq[0],
        band(FilterType::Peak, 20.0, 12.0, 0.1)
    );

    set(&mut engine, 0, band(FilterType::Peak, 1e6, -99.0, 99.0));
    assert_eq!(
        engine.state().eq[0],
        band(FilterType::Peak, 20_000.0, -12.0, 10.0)
    );
}

#[test]
fn a_band_that_does_not_exist_is_ignored() {
    let (_fake, _settings, mut engine) = setup();
    let before = engine.state();

    set(&mut engine, 5, band(FilterType::Peak, 1000.0, 6.0, 1.0));
    engine.send(Command::ResetBand(5));

    assert_eq!(engine.state(), before);
}

#[test]
fn a_band_can_be_put_back_to_its_default() {
    let (_fake, _settings, mut engine) = setup();
    let first = engine.state().eq;
    set(&mut engine, 4, band(FilterType::LowPass, 900.0, 3.0, 2.0));

    engine.send(Command::ResetBand(4));

    assert_eq!(engine.state().eq, first);
}

#[test]
fn the_eq_is_remembered_after_a_restart() {
    let (fake, settings, mut engine) = setup();
    let shape = band(FilterType::HighShelf, 6000.0, -7.0, 0.71);
    set(&mut engine, 3, shape);
    engine.send(Command::SetEqOn(false));
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert_eq!(engine.state().eq[3], shape);
    assert!(!engine.state().eq_on);
}

/// The window sends commands as JSON.
#[test]
fn the_eq_commands_read_from_json() {
    let (_fake, _settings, mut engine) = setup();
    let send = |engine: &mut Engine, json: &str| engine.send(serde_json::from_str(json).unwrap());

    send(
        &mut engine,
        r#"{"type":"set_band","value":{"index":1,"band":{"kind":"low_shelf","frequency":300,"gain_db":3,"q":1}}}"#,
    );
    send(&mut engine, r#"{"type":"set_eq_on","value":false}"#);

    assert_eq!(
        engine.state().eq[1],
        band(FilterType::LowShelf, 300.0, 3.0, 1.0)
    );
    assert!(!engine.state().eq_on);
}
