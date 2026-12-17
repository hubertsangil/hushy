//! Mute sends silence, bypass sends the raw microphone, and mute wins.

mod support;

use hushy_engine::{Command, Engine};
use support::*;

/// An engine passing `usb` to `speakers`, with noise cancellation left on.
fn running(fake: &FakeDevices, settings: &tempfile::TempDir) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine
}

/// What the speakers play while the microphone delivers `signal`.
fn play(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("speakers", 1), signal)
}

fn is_raw(heard: &[f32], signal: &[f32]) -> bool {
    let (_, audio) = after_silence(heard);
    !audio.is_empty() && audio == &signal[..audio.len()]
}

#[test]
fn muting_sends_silence() {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = running(&fake, &settings);
    engine.send(Command::SetBypass(true));
    play(&fake, &ramp(BLOCK * 10));

    engine.send(Command::SetMute(true));
    let heard = play(&fake, &ramp(BLOCK * 10));

    assert!(engine.state().mute);
    // The first 10 ms may still be fading out.
    assert!(heard[BLOCK..].iter().all(|&s| s == 0.0));
}

#[test]
fn muting_and_unmuting_fade_instead_of_clicking() {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = running(&fake, &settings);
    engine.send(Command::SetBypass(true));
    let steady = vec![0.5; BLOCK * 10];
    let mut heard = play(&fake, &steady);

    engine.send(Command::SetMute(true));
    heard.extend(play(&fake, &steady));
    engine.send(Command::SetMute(false));
    heard.extend(play(&fake, &steady));

    let (_, audio) = after_silence(&heard);
    let worst = audio
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(worst < 0.01, "stepped by {worst}");
    assert_eq!(*audio.last().unwrap(), 0.5);
}

#[test]
fn bypass_sends_the_raw_microphone_and_leaves_the_noise_switch_alone() {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = running(&fake, &settings);

    engine.send(Command::SetBypass(true));
    let signal = ramp(BLOCK * 10);
    let heard = play(&fake, &signal);

    assert!(is_raw(&heard, &signal));
    assert!(engine.state().bypass);
    assert!(engine.state().noise);
}

#[test]
fn turning_bypass_off_cancels_noise_again() {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = running(&fake, &settings);
    engine.send(Command::SetBypass(true));
    play(&fake, &ramp(BLOCK * 10));

    engine.send(Command::SetBypass(false));
    let signal = ramp(BLOCK * 10);
    let heard = play(&fake, &signal);

    assert!(!is_raw(&heard, &signal));
}

#[test]
fn bypass_never_removes_mute() {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = running(&fake, &settings);
    engine.send(Command::SetMute(true));

    for bypass in [true, false] {
        engine.send(Command::SetBypass(bypass));
        let heard = play(&fake, &ramp(BLOCK * 10));

        assert!(engine.state().mute);
        assert!(heard.iter().all(|&s| s == 0.0), "live with bypass {bypass}");
    }
}

#[test]
fn a_muted_microphone_stays_muted_after_a_restart() {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = running(&fake, &settings);
    engine.send(Command::SetMute(true));
    engine.send(Command::SetBypass(true));
    drop(engine);

    let engine = Engine::new(fake.clone(), settings.path());

    assert!(engine.state().mute);
    assert!(!engine.state().bypass);
    let heard = play(&fake, &ramp(BLOCK * 10));
    assert!(
        heard.iter().all(|&s| s == 0.0),
        "not one sample may get out"
    );
}
