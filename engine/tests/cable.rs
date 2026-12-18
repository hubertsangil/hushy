mod support;

use hushy_engine::{Command, Engine, Status};
use support::*;

fn without_cable() -> FakeDevices {
    let fake = FakeDevices::default();
    fake.plug_input("usb", "USB Microphone");
    fake.plug_output("speakers", "Speakers");
    fake
}

#[test]
fn the_virtual_cable_is_the_output_until_another_is_chosen() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::SelectInput("usb".into()));

    let state = engine.state();
    assert_eq!(state.cable.unwrap().name, "CABLE Input");
    assert_eq!(state.output.unwrap().name, "CABLE Input");
    assert_eq!(state.status, Status::Running);
    assert!(fake.is_open("cable"));
}

#[test]
fn a_chosen_output_is_kept_even_with_a_cable_installed() {
    let fake = FakeDevices::standard();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    drop(engine);

    let engine = Engine::new(fake.clone(), settings.path());

    assert_eq!(engine.state().output.unwrap().name, "Speakers");
    assert!(!fake.is_open("cable"));
}

#[test]
fn a_missing_cable_is_reported() {
    let settings = tempfile::tempdir().unwrap();

    let engine = Engine::new(without_cable(), settings.path());

    let state = engine.state();
    assert!(state.cable.is_none());
    assert!(state.output.is_none());
}

#[test]
fn a_cable_installed_later_becomes_the_output_on_refresh() {
    let fake = without_cable();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SelectInput("usb".into()));

    fake.plug_output("cable", "CABLE Input (VB-Audio Virtual Cable)");
    engine.send(Command::Refresh);

    let state = engine.state();
    assert_eq!(state.output.unwrap().id, "cable");
    assert_eq!(state.status, Status::Running);
    assert!(fake.is_open("cable"));
}

/// BlackHole, the cable on macOS, has the same name at both ends.
fn with_blackhole() -> FakeDevices {
    let fake = without_cable();
    fake.plug_output("blackhole", "BlackHole 2ch");
    fake.plug_input("blackhole-mic", "BlackHole 2ch");
    fake.set_defaults("usb", "usb");
    fake
}

#[test]
fn blackhole_is_the_virtual_cable_on_macos() {
    let fake = with_blackhole();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::SelectInput("usb".into()));

    let state = engine.state();
    assert_eq!(state.cable.unwrap().id, "blackhole");
    assert_eq!(state.output.unwrap().id, "blackhole");
    assert_eq!(state.status, Status::Running);
    assert!(state.default_mic);
    assert_eq!(fake.defaults().device.as_deref(), Some("blackhole-mic"));
}

#[test]
fn a_refused_change_names_blackhole() {
    let fake = with_blackhole();
    fake.refuse_defaults();
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::SelectInput("usb".into()));

    let warning = engine.state().warning.unwrap();
    assert!(warning.contains("Choose BlackHole 2ch"), "{warning}");
}
