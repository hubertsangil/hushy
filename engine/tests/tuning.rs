//! Input gain, noise cancellation strength, and what the engine reports about them.

mod support;

use hushy_engine::{Command, Engine};
use support::*;

/// An engine passing `usb` to `speakers`.
fn running(fake: &FakeDevices, settings: &tempfile::TempDir, noise: bool) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine.send(Command::SetNoise(noise));
    engine
}

fn setup(noise: bool) -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let engine = running(&fake, &settings, noise);
    (fake, settings, engine)
}

/// What the speakers play while the microphone delivers `signal`.
fn play(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("speakers", 1), signal)
}

/// Steady noise, the same on every run.
fn noise(samples: usize) -> Vec<f32> {
    let mut seed: u32 = 1;
    let mut rumble = 0.0;
    (0..samples)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let white = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            rumble += 0.05 * (white - rumble);
            rumble * 0.2
        })
        .collect()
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
fn gain_starts_on_and_noise_strength_at_full() {
    // The first preset sets the gain itself: see presets.rs.
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let engine = running(&fake, &settings, true);

    let state = engine.state();

    assert_eq!((state.gain_on, state.strength), (true, 100.0));
}

#[test]
fn gain_raises_and_lowers_the_microphone_by_decibels() {
    for (db, expected) in [(6.0, 0.19953), (-24.0, 0.00631), (24.0, 1.0)] {
        let (fake, _settings, mut engine) = setup(false);
        engine.send(Command::SetGain(db));
        play(&fake, &vec![0.1; BLOCK * 10]);

        let heard = play(&fake, &vec![0.1; BLOCK * 10]);

        // +24 dB would be 1.58: nothing goes out beyond full scale.
        assert_close(*heard.last().unwrap(), expected, 0.0001);
    }
}

#[test]
fn values_out_of_range_are_brought_into_it() {
    let (_fake, _settings, mut engine) = setup(false);

    engine.send(Command::SetGain(100.0));
    engine.send(Command::SetStrength(250.0));
    assert_eq!(
        (engine.state().gain_db, engine.state().strength),
        (24.0, 100.0)
    );

    engine.send(Command::SetGain(-100.0));
    engine.send(Command::SetStrength(-5.0));
    assert_eq!(
        (engine.state().gain_db, engine.state().strength),
        (-24.0, 0.0)
    );
}

#[test]
fn turning_gain_off_passes_the_microphone_and_keeps_the_value() {
    let (fake, _settings, mut engine) = setup(false);
    engine.send(Command::SetGain(12.0));
    engine.send(Command::SetGainOn(false));
    play(&fake, &ramp(BLOCK * 10));

    let heard = play(&fake, &vec![0.1; BLOCK * 10]);

    assert_eq!(*heard.last().unwrap(), 0.1);
    assert_eq!(engine.state().gain_db, 12.0);
    assert!(!engine.state().gain_on);
}

#[test]
fn bypass_leaves_the_gain_out() {
    let (fake, _settings, mut engine) = setup(false);
    engine.send(Command::SetGain(12.0));
    engine.send(Command::SetBypass(true));
    play(&fake, &ramp(BLOCK * 10));

    let heard = play(&fake, &vec![0.1; BLOCK * 10]);

    assert_eq!(*heard.last().unwrap(), 0.1);
}

#[test]
fn changing_the_gain_does_not_click() {
    let (fake, _settings, mut engine) = setup(false);
    let steady = vec![0.25; BLOCK * 10];
    let mut heard = play(&fake, &steady);

    engine.send(Command::SetGain(12.0));
    heard.extend(play(&fake, &steady));

    let (_, audio) = after_silence(&heard);
    let step = largest_step(audio);
    assert!(step < 0.002, "stepped by {step}");
    assert_close(*audio.last().unwrap(), 0.99527, 0.0001);
}

#[test]
fn at_no_strength_the_microphone_is_only_delayed() {
    let (fake, _settings, mut engine) = setup(true);
    engine.send(Command::SetStrength(0.0));
    let signal = noise(BLOCK * 50);
    // The strength fades to its new value first.
    play(&fake, &signal);

    let heard = play(&fake, &signal);

    let lag = (0..BLOCK * 5)
        .find(|&lag| heard[lag..lag + BLOCK] == signal[..BLOCK])
        .expect("the microphone never arrived unchanged");
    assert_eq!(&heard[lag..], &signal[..heard.len() - lag]);
}

#[test]
fn strength_blends_the_cleaned_voice_with_the_microphone_in_step() {
    let signal = noise(BLOCK * 100);
    let at = |strength| {
        let (fake, settings) = (FakeDevices::standard(), flat_settings());
        let mut engine = running(&fake, &settings, false);
        engine.send(Command::SetStrength(strength));
        // Restarted, so that the strength is in place from the first sample.
        drop(engine);
        let _engine = running(&fake, &settings, true);
        play(&fake, &signal)
    };

    let (none, half, full) = (at(0.0), at(50.0), at(100.0));

    let worst = (0..half.len())
        .map(|n| (half[n] - (none[n] + full[n]) / 2.0).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-5, "differs by {worst}");
}

#[test]
fn the_tuning_is_remembered_after_a_restart() {
    let (fake, settings, mut engine) = setup(false);
    engine.send(Command::SetGain(6.0));
    engine.send(Command::SetGainOn(false));
    engine.send(Command::SetStrength(80.0));
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    let state = engine.state();
    assert_eq!(
        (state.gain_db, state.gain_on, state.strength),
        (6.0, false, 80.0)
    );
}

#[test]
fn the_level_after_gain_is_metered_beside_the_microphones() {
    let (fake, _settings, mut engine) = setup(false);
    engine.send(Command::SetGain(12.0));
    play(&fake, &vec![0.1; BLOCK * 10]);
    engine.meters();

    play(&fake, &vec![0.1; BLOCK * 10]);

    let meters = engine.meters();
    assert_close(meters.input.db, -20.0, 0.1);
    assert_close(meters.gained.db, -8.0, 0.1);
}

#[test]
fn the_noise_removed_is_reported_in_decibels() {
    let removed = |noise_on, strength| {
        let (fake, _settings, mut engine) = setup(noise_on);
        engine.send(Command::SetStrength(strength));
        play(&fake, &noise(BLOCK * 200));
        engine.meters();
        play(&fake, &noise(BLOCK * 100));
        engine.meters().removed_db
    };

    assert!(removed(true, 100.0) > 15.0);
    // Half the microphone left in cannot take off more than about 6 dB.
    assert!((3.0..8.0).contains(&removed(true, 50.0)));
    assert_close(removed(true, 0.0), 0.0, 0.01);
    assert_eq!(removed(false, 100.0), 0.0);
}

#[test]
fn added_latency_counts_the_buffers_and_noise_cancellation() {
    // 10 ms capture blocks, 10 ms held back and 10 ms playback blocks.
    for (noise_on, expected) in [(false, 30.0), (true, 40.0)] {
        let (fake, _settings, engine) = setup(noise_on);

        play(&fake, &ramp(BLOCK * 20));

        assert_close(engine.meters().latency_ms, expected, 0.5);
    }
}

#[test]
fn nothing_running_adds_no_latency() {
    let (fake, _settings, mut engine) = setup(false);
    play(&fake, &ramp(BLOCK * 20));

    engine.quit();

    assert_eq!(engine.meters().latency_ms, 0.0);
}

/// A blend of signals out of step would sound hollow. The voice must sit at the
/// same place in time whether it is cleaned or not.
#[test]
fn the_cleaned_voice_and_the_microphone_line_up() {
    let wav = include_bytes!("fixtures/voice.wav");
    let said: Vec<f32> = wav[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| i16::from_le_bytes(b) as f32 / 32_768.0)
        .collect();
    // The shift against what was said that matches it best.
    let delay = |strength| {
        let (fake, _settings, mut engine) = setup(true);
        engine.send(Command::SetStrength(strength));
        let heard = play(&fake, &said);
        let score =
            |lag: usize| -> f32 { said.iter().zip(&heard[lag..]).map(|(a, b)| a * b).sum() };
        (0..RATE as usize / 20)
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap()
    };

    let (untouched, cleaned): (usize, usize) = (delay(0.0), delay(100.0));

    assert!(
        untouched.abs_diff(cleaned) <= 5,
        "untouched after {untouched} samples, cleaned after {cleaned}"
    );
}
