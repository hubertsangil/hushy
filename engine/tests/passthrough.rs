//! With noise cancellation off, the microphone reaches the output untouched.

mod support;

use hushy_engine::{Command, Engine, Status};
use support::*;

#[test]
fn selecting_a_microphone_and_an_output_passes_audio_through_unchanged() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));

    select(&mut engine, "usb", "speakers");

    assert_eq!(engine.state().status, Status::Running);
    let signal = ramp(BLOCK * 50);
    let heard = run(&fake, ("usb", 1), ("speakers", 1), &signal);
    let (delay, audio) = after_silence(&heard);
    assert!(delay <= 3 * BLOCK, "added {delay} samples of delay");
    assert_eq!(audio, &signal[..audio.len()]);
}

#[test]
fn state_lists_every_microphone_and_output_before_anything_is_selected() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let engine = Engine::new(fake, settings.path());

    let state = engine.state();

    let names = |devices: &[hushy_engine::Device]| {
        devices.iter().map(|d| d.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&state.inputs), ["USB Microphone", "Webcam"]);
    assert_eq!(names(&state.outputs), ["Speakers", "CABLE Input"]);
    assert_eq!(state.status, Status::Idle);
}

#[test]
fn refresh_lists_a_microphone_plugged_in_later() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));

    fake.plug_input("headset", "Headset");
    engine.send(Command::Refresh);

    assert!(engine.state().inputs.iter().any(|d| d.name == "Headset"));
}

#[test]
fn a_stereo_output_gets_the_microphone_on_both_channels() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    select(&mut engine, "usb", "speakers");

    let signal = ramp(BLOCK * 10);
    let heard = run(&fake, ("usb", 1), ("speakers", 2), &signal);

    let (left, right): (Vec<f32>, Vec<f32>) = heard.chunks(2).map(|f| (f[0], f[1])).unzip();
    assert_eq!(left, right);
    let (_, audio) = after_silence(&left);
    assert!(!audio.is_empty());
    assert_eq!(audio, &signal[..audio.len()]);
}

#[test]
fn a_stereo_microphone_is_mixed_down_evenly() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    select(&mut engine, "usb", "speakers");

    let stereo = [0.5, 0.25].repeat(BLOCK * 4);
    let heard = run(&fake, ("usb", 2), ("speakers", 1), &stereo);

    let (_, audio) = after_silence(&heard);
    assert!(!audio.is_empty());
    assert!(audio.iter().all(|&s| s == 0.375));
}

#[test]
fn the_output_runs_at_the_microphones_sample_rate() {
    let fake = FakeDevices::standard();
    fake.set_rate("usb", 44_100);
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));

    select(&mut engine, "usb", "speakers");

    assert_eq!(fake.playback_rate("speakers"), Some(44_100));
}

#[test]
fn choosing_another_microphone_closes_the_first() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    select(&mut engine, "usb", "speakers");

    engine.send(Command::SelectInput("webcam".into()));

    assert!(!fake.is_open("usb"));
    assert_eq!(engine.state().input.unwrap().name, "Webcam");
    let signal = ramp(BLOCK * 10);
    let heard = run(&fake, ("webcam", 1), ("speakers", 1), &signal);
    let (_, audio) = after_silence(&heard);
    assert!(!audio.is_empty());
    assert_eq!(audio, &signal[..audio.len()]);
}

#[test]
fn audio_that_piles_up_is_skipped_so_delay_stays_bounded() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    select(&mut engine, "usb", "speakers");

    // Half a second arrives while the output is stalled.
    let signal = ramp(BLOCK * 50);
    for block in signal.chunks(BLOCK) {
        fake.speak("usb", block, 1);
    }
    let heard = fake.hear("speakers", BLOCK, 1);

    let newest_kept = signal.len() - 2 * BLOCK;
    assert_eq!(heard, &signal[newest_kept..newest_kept + BLOCK]);
}

#[test]
fn audio_that_arrives_before_the_output_starts_is_not_kept_as_delay() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    select(&mut engine, "usb", "speakers");

    // The microphone opens first: 40 ms arrives before the output first asks.
    let signal = ramp(BLOCK * 4);
    for block in signal.chunks(BLOCK) {
        fake.speak("usb", block, 1);
    }
    let heard = fake.hear("speakers", BLOCK, 1);

    // Only the block being played and the cushion behind it are left.
    assert_eq!(heard, &signal[2 * BLOCK..3 * BLOCK]);
}

#[test]
fn a_device_that_cannot_open_is_reported() {
    let fake = FakeDevices::standard();
    fake.break_device("speakers");
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));

    select(&mut engine, "usb", "speakers");

    let state = engine.state();
    assert_eq!(state.status, Status::Failed);
    assert_eq!(state.warning.as_deref(), Some("cannot open speakers"));
    assert!(!fake.is_open("usb"), "the microphone must not stay open");
}
