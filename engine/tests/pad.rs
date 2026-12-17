//! The voice pad: tone, room, and holding to compare.

mod support;

use std::f32::consts::TAU;

use hushy_engine::{Command, Engine};
use support::*;

/// An engine passing `usb` to `speakers`, without noise cancellation.
fn setup() -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine.send(Command::SetNoise(false));
    (fake, settings, engine)
}

/// What the speakers play while the microphone delivers `signal`.
fn play(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("speakers", 1), signal)
}

/// How much louder, in dB, a tone comes out than it went in.
fn response_at(fake: &FakeDevices, frequency: f32) -> f32 {
    let tone: Vec<f32> = (0..RATE)
        .map(|n| 0.1 * (TAU * frequency * n as f32 / RATE as f32).sin())
        .collect();
    let heard = play(fake, &tone);
    let half = tone.len() / 2;
    let power = |s: &[f32]| s[half..].iter().map(|s| s * s).sum::<f32>();
    10.0 * (power(&heard) / power(&tone)).log10()
}

/// A short noise burst, then silence.
fn burst() -> Vec<f32> {
    let mut seed = 1u32;
    let mut signal: Vec<f32> = (0..BLOCK * 10)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 65_536.0 * 0.4 - 0.2
        })
        .collect();
    signal.resize(RATE as usize * 2, 0.0);
    signal
}

fn energy(samples: &[f32]) -> f32 {
    samples.iter().map(|s| s * s).sum()
}

#[test]
fn the_pad_starts_neutral() {
    let (_fake, _settings, engine) = setup();
    let state = engine.state();

    assert_eq!((state.tone, state.room, state.compare), (0.0, 0.0, false));
    assert!(state.tone_curve.iter().all(|db| db.abs() < 1e-6));
}

#[test]
fn bright_lifts_the_top_and_trims_the_bottom_and_warm_does_the_reverse() {
    for (tone, low, high) in [(100.0, -9.0, 10.0), (-100.0, 6.0, -10.0)] {
        let (fake, _settings, mut engine) = setup();
        engine.send(Command::SetTone(tone));

        let (bottom, top) = (response_at(&fake, 30.0), response_at(&fake, 18_000.0));

        assert!((bottom - low).abs() < 0.3, "at {tone}, low {bottom}");
        assert!((top - high).abs() < 0.3, "at {tone}, high {top}");
    }
}

/// Most of a voice is under 5 kHz: the change has to be heard there.
#[test]
fn tone_is_plainly_audible_on_a_voice() {
    let gain = |tone, frequency| {
        let (fake, _settings, mut engine) = setup();
        engine.send(Command::SetTone(tone));
        response_at(&fake, frequency)
    };

    assert!(gain(100.0, 3000.0) - gain(-100.0, 3000.0) > 14.0);
    assert!(gain(-100.0, 200.0) - gain(100.0, 200.0) > 9.0);
}

#[test]
fn tone_leaves_the_bands_alone_and_shows_in_both_curves() {
    let (_fake, _settings, mut engine) = setup();
    let bands = engine.state().eq;

    engine.send(Command::SetTone(60.0));
    let state = engine.state();

    assert_eq!(state.eq, bands);
    assert_eq!(state.eq_curve, state.tone_curve);
    assert!(state.tone_curve[240] > 2.0);
}

#[test]
fn room_adds_an_echo_that_dies_away_and_does_not_delay_the_voice() {
    let signal = burst();
    let dry = play(&setup().0, &signal);
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetRoom(100.0));

    let wet = play(&fake, &signal);

    let start = after_silence(&dry).0;
    assert_eq!(after_silence(&wet).0, start);
    // The first 20 ms arrive before any echo can.
    assert_eq!(wet[start..start + 960], dry[start..start + 960]);
    let tail = |s: &[f32], from: usize| energy(&s[start + from..start + from + 4800]);
    assert_eq!(tail(&dry, 9600), 0.0);
    assert!(tail(&wet, 9600) > 1e-4);
    assert!(tail(&wet, 72_000) < tail(&wet, 9600) / 1000.0);
}

#[test]
fn what_turns_the_pad_off_leaves_the_voice_dry_and_keeps_the_settings() {
    let off = [
        Command::SetEqOn(false),
        Command::SetBypass(true),
        Command::SetCompare(true),
    ];
    for command in off {
        let (fake, _settings, mut engine) = setup();
        engine.send(Command::SetTone(100.0));
        engine.send(Command::SetRoom(100.0));
        engine.send(command);
        play(&fake, &vec![0.0; RATE as usize]);

        let signal = ramp(BLOCK * 20);
        let heard = play(&fake, &signal);

        let (delay, audio) = after_silence(&heard);
        assert_eq!(audio, &signal[..signal.len() - delay]);
        assert_eq!((engine.state().tone, engine.state().room), (100.0, 100.0));
    }
}

#[test]
fn moving_the_pad_does_not_click() {
    let (fake, _settings, mut engine) = setup();
    let steady = vec![0.2; BLOCK * 20];
    let mut heard = play(&fake, &steady);
    let changes = [
        Command::SetTone(100.0),
        Command::SetTone(-100.0),
        Command::SetRoom(100.0),
        Command::SetCompare(true),
        Command::SetCompare(false),
        Command::SetRoom(0.0),
    ];

    for change in changes {
        engine.send(change);
        heard.extend(play(&fake, &steady));
    }

    let (_, audio) = after_silence(&heard);
    let step = audio
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(step < 0.01, "stepped by {step}");
}

#[test]
fn values_out_of_range_are_brought_into_it() {
    let (_fake, _settings, mut engine) = setup();

    engine.send(Command::SetTone(500.0));
    engine.send(Command::SetRoom(-5.0));
    assert_eq!((engine.state().tone, engine.state().room), (100.0, 0.0));
}

#[test]
fn the_pad_is_remembered_after_a_restart_but_comparing_is_not() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::SetTone(40.0));
    engine.send(Command::SetRoom(25.0));
    engine.send(Command::SetCompare(true));
    drop(engine);

    let state = Engine::new(fake, settings.path()).state();

    assert_eq!((state.tone, state.room, state.compare), (40.0, 25.0, false));
}

/// The window sends commands as JSON.
#[test]
fn the_pad_commands_read_from_json() {
    let (_fake, _settings, mut engine) = setup();
    for json in [
        r#"{"type":"set_tone","value":-50}"#,
        r#"{"type":"set_room","value":35}"#,
        r#"{"type":"set_compare","value":true}"#,
    ] {
        engine.send(serde_json::from_str(json).unwrap());
    }

    let state = engine.state();
    assert_eq!((state.tone, state.room, state.compare), (-50.0, 35.0, true));
}
