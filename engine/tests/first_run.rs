//! The first start guides the user to a microphone and warns about the setups
//! that sound bad.

mod support;

use hushy_engine::{Command, Engine};
use support::*;

/// The standard devices, a Bluetooth headset, and the cable's microphone end.
fn fake() -> FakeDevices {
    let fake = FakeDevices::standard();
    fake.plug_input("headset", "Headset (ACCENTUM Hands-Free AG Audio)");
    fake.make_hands_free("headset");
    fake.plug_input("cable-mic", "CABLE Output (VB-Audio Virtual Cable)");
    fake
}

fn level(engine: &Engine, id: &str) -> Option<f32> {
    let levels = engine.input_levels();
    levels.iter().find(|l| l.id == id).map(|l| l.meter.db)
}

#[test]
fn bluetooth_hands_free_microphones_are_marked() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());

    let engine = Engine::new(fake.clone(), settings.path());

    assert_eq!(engine.state().hands_free, vec!["headset".to_owned()]);
}

#[test]
fn a_hands_free_microphone_in_use_warns_about_its_quality() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::SelectInput("headset".into()));

    let state = engine.state();
    assert_eq!(state.status, hushy_engine::Status::Running);
    assert!(state.warning.unwrap().contains("low quality"));
}

#[test]
fn other_microphones_give_no_quality_warning() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::SelectInput("usb".into()));

    assert_eq!(engine.state().warning, None);
}

#[test]
fn equalizer_apo_is_reported_when_installed() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    assert!(!Engine::new(fake.clone(), settings.path()).state().equalizer_apo);

    fake.install_equalizer_apo();

    assert!(Engine::new(fake.clone(), settings.path()).state().equalizer_apo);
}

#[test]
fn listening_shows_which_microphone_the_user_talks_into() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::ListenToInputs(true));
    fake.speak("webcam", &[0.5; BLOCK], 1);

    assert!(level(&engine, "webcam").unwrap() > -7.0);
    assert_eq!(level(&engine, "usb"), Some(-120.0));
    assert_eq!(level(&engine, "headset"), Some(-120.0));
}

#[test]
fn the_cable_is_not_one_of_the_microphones_listened_to() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::ListenToInputs(true));

    assert!(!fake.is_open("cable-mic"));
    assert_eq!(level(&engine, "cable-mic"), None);
}

#[test]
fn listening_gives_each_microphone_its_sample_rate() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    fake.set_rate("webcam", 16_000);
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::ListenToInputs(true));

    let levels = engine.input_levels();
    let webcam = levels.iter().find(|l| l.id == "webcam").unwrap();
    assert_eq!(webcam.rate, Some(16_000));
}

#[test]
fn stopping_listening_closes_the_microphones() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::ListenToInputs(true));

    engine.send(Command::ListenToInputs(false));

    assert!(!fake.is_open("webcam"));
    assert!(!fake.is_open("usb"));
    assert!(engine.input_levels().is_empty());
}

#[test]
fn the_chosen_microphone_keeps_feeding_the_cable_while_listening() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::ListenToInputs(true));

    select(&mut engine, "usb", "cable");
    engine.send(Command::SetBypass(true));
    let heard = run(&fake, ("usb", 1), ("cable", 1), &[0.25; BLOCK * 20]);

    assert!(heard.iter().any(|&s| s != 0.0));
    // It is listed with the others, which are still listened to.
    fake.speak("webcam", &[0.5; BLOCK], 1);
    let levels = engine.input_levels();
    let db = |id: &str| levels.iter().find(|l| l.id == id).unwrap().meter.db;
    assert!(db("webcam") > -7.0);
    assert!(db("usb") > -13.0);
}

#[test]
fn reading_the_levels_leaves_the_input_meter_alone() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::ListenToInputs(true));
    run(&fake, ("usb", 1), ("cable", 1), &[0.25; BLOCK * 20]);

    engine.input_levels();

    assert!(engine.meters().input.db > -13.0);
}

#[test]
fn a_microphone_plugged_in_while_listening_is_listened_to() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::ListenToInputs(true));

    fake.plug_input("new", "New microphone");
    engine.send(Command::Watch);

    assert!(fake.is_open("new"));
    assert_eq!(level(&engine, "new"), Some(-120.0));
}

#[test]
fn a_microphone_that_cannot_open_is_listed_without_a_level() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    fake.break_device("webcam");
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::ListenToInputs(true));

    assert_eq!(level(&engine, "webcam"), None);
    assert_eq!(level(&engine, "usb"), Some(-120.0));
}
