//! Disconnects, engine errors and clock drift.

mod support;

use hushy_engine::{Command, Engine, Status};
use support::*;

/// An engine passing `usb` to `speakers` with noise cancellation off.
fn running(fake: &FakeDevices, settings: &tempfile::TempDir) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    select(&mut engine, "usb", "speakers");
    engine
}

fn hears_the_microphone(fake: &FakeDevices) -> bool {
    let signal = ramp(BLOCK * 10);
    let heard = run(fake, ("usb", 1), ("speakers", 1), &signal);
    let (_, audio) = after_silence(&heard);
    !audio.is_empty() && audio == &signal[..audio.len()]
}

#[test]
fn a_disconnected_microphone_is_warned_about_and_not_replaced() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = running(&fake, &settings);

    fake.unplug("usb");
    engine.send(Command::Watch);
    engine.send(Command::Watch);

    let state = engine.state();
    assert_eq!(state.status, Status::Failed);
    assert_eq!(
        state.warning.as_deref(),
        Some("USB Microphone is not connected")
    );
    assert_eq!(state.input.unwrap().id, "usb");
    assert!(!fake.is_open("webcam"));
    assert!(!fake.is_open("speakers"));
}

#[test]
fn processing_resumes_when_the_same_microphone_reconnects() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = running(&fake, &settings);
    fake.unplug("usb");
    engine.send(Command::Watch);

    fake.plug_input("usb", "USB Microphone");
    engine.send(Command::Watch);

    let state = engine.state();
    assert_eq!(state.status, Status::Running);
    assert_eq!(state.warning, None);
    assert!(hears_the_microphone(&fake));
}

#[test]
fn watching_healthy_audio_leaves_it_alone() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = running(&fake, &settings);
    fake.speak("usb", &ramp(BLOCK * 3), 1);

    engine.send(Command::Watch);

    // Reopened streams would have lost what was waiting to be played.
    assert!(fake.hear("speakers", BLOCK, 1)[0] != 0.0);
}

#[test]
fn watching_after_quitting_does_not_start_audio_again() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = running(&fake, &settings);
    engine.quit();

    engine.send(Command::Watch);

    assert_eq!(engine.state().status, Status::Idle);
    assert!(!fake.is_open("usb"));
}

const RESTARTED: &str = "Audio stopped after an error and was restarted";

#[test]
fn a_stream_that_fails_is_restarted_with_a_warning() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = running(&fake, &settings);

    fake.fail_stream("speakers");
    engine.send(Command::Watch);
    engine.send(Command::Watch);

    let state = engine.state();
    assert_eq!(state.status, Status::Running);
    assert_eq!(state.warning.as_deref(), Some(RESTARTED));
    assert!(hears_the_microphone(&fake));
}

#[test]
fn a_crash_while_processing_is_restarted_with_a_warning() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = running(&fake, &settings);

    // No real device has zero channels, so processing it panics.
    fake.speak("usb", &[0.5; BLOCK], 0);
    engine.send(Command::Watch);

    assert_eq!(engine.state().warning.as_deref(), Some(RESTARTED));
    assert!(hears_the_microphone(&fake));
}

#[test]
fn a_restart_that_cannot_happen_yet_is_tried_again() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = running(&fake, &settings);
    fake.fail_stream("usb");
    fake.break_device("usb");
    engine.send(Command::Watch);
    assert_eq!(engine.state().status, Status::Failed);
    assert_eq!(engine.state().warning.as_deref(), Some("cannot open usb"));

    fake.repair_device("usb");
    engine.send(Command::Watch);

    assert_eq!(engine.state().status, Status::Running);
    assert_eq!(engine.state().warning.as_deref(), Some(RESTARTED));
}

/// A minute of a 200 Hz tone from a microphone whose clock delivers `extra`
/// samples more than the output takes, every other 10 ms block.
fn drifting(extra: isize) -> Vec<f32> {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let _engine = running(&fake, &settings);
    let mut tone = (0..).map(|n| {
        (0.5 * (std::f64::consts::TAU * 200.0 * f64::from(n) / f64::from(RATE)).sin()) as f32
    });
    let mut heard = Vec::new();
    for block in 0..6000 {
        let spoken = BLOCK.saturating_add_signed(if block % 2 == 0 { extra } else { 0 });
        let samples: Vec<f32> = tone.by_ref().take(spoken).collect();
        fake.speak("usb", &samples, 1);
        heard.extend(fake.hear("speakers", BLOCK, 1));
    }
    heard
}

/// A dropout or a skip makes a step far larger than the tone's own largest, 0.0131.
fn assert_unbroken(heard: &[f32]) {
    let (_, audio) = after_silence(heard);
    assert!(audio.len() > heard.len() - 5 * BLOCK);
    let worst = audio
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(worst < 0.015, "stepped by {worst}");
}

#[test]
fn a_microphone_running_fast_neither_clicks_nor_drops_out() {
    assert_unbroken(&drifting(1));
}

#[test]
fn a_microphone_running_slow_neither_clicks_nor_drops_out() {
    assert_unbroken(&drifting(-1));
}
