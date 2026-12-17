mod support;

use hushy_engine::{Command, Engine, Status};
use support::*;

#[test]
fn the_chosen_devices_play_again_after_a_restart() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    select(&mut engine, "webcam", "cable");
    drop(engine);

    let engine = Engine::new(fake.clone(), settings.path());

    let state = engine.state();
    assert_eq!(state.status, Status::Running);
    assert_eq!(state.input.unwrap().name, "Webcam");
    assert_eq!(state.output.unwrap().name, "CABLE Input");
    let signal = ramp(BLOCK * 10);
    let heard = run(&fake, ("webcam", 1), ("cable", 1), &signal);
    let (_, audio) = after_silence(&heard);
    assert!(!audio.is_empty());
    assert_eq!(audio, &signal[..audio.len()]);
}

#[test]
fn a_missing_microphone_is_never_replaced_by_another() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    drop(engine);
    fake.unplug("usb");

    let engine = Engine::new(fake.clone(), settings.path());

    let state = engine.state();
    assert_eq!(state.status, Status::Failed);
    assert_eq!(state.input.unwrap().name, "USB Microphone");
    assert!(!fake.is_open("webcam"));
    assert!(state.warning.is_some());
}

#[test]
fn a_damaged_settings_file_starts_with_nothing_selected() {
    let settings = tempfile::tempdir().unwrap();
    std::fs::write(settings.path().join("settings.json"), "{ not json").unwrap();

    let engine = Engine::new(FakeDevices::standard(), settings.path());

    assert_eq!(engine.state().status, Status::Idle);
    assert!(engine.state().input.is_none());
}
