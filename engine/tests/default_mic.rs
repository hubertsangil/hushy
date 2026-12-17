//! While Hushy feeds the virtual cable, apps that use the default microphone hear it.

mod support;

use hushy_engine::{Command, DefaultMics, Engine};
use support::*;

/// The standard devices plus the cable's microphone end, with the USB
/// microphone as the default and the webcam for calls.
fn fake() -> FakeDevices {
    let fake = FakeDevices::standard();
    fake.plug_input("cable-mic", "CABLE Output (VB-Audio Virtual Cable)");
    fake.set_defaults("usb", "webcam");
    fake
}

fn mics(device: &str, communications: &str) -> DefaultMics {
    DefaultMics {
        device: Some(device.into()),
        communications: Some(communications.into()),
    }
}

fn start(fake: &FakeDevices, settings: &tempfile::TempDir) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SelectInput("usb".into()));
    engine
}

#[test]
fn feeding_the_cable_makes_it_the_default_microphone() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());

    let engine = start(&fake, &settings);

    assert_eq!(fake.defaults(), mics("cable-mic", "cable-mic"));
    assert!(engine.state().default_mic);
}

#[test]
fn nothing_changes_before_a_microphone_is_chosen() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());

    let engine = Engine::new(fake.clone(), settings.path());

    assert_eq!(fake.defaults(), mics("usb", "webcam"));
    assert!(!engine.state().default_mic);
}

#[test]
fn quitting_puts_the_previous_defaults_back() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = start(&fake, &settings);

    engine.quit();

    assert_eq!(fake.defaults(), mics("usb", "webcam"));
}

#[test]
fn the_previous_defaults_survive_a_sudden_stop() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    drop(start(&fake, &settings)); // no quit

    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.quit();

    assert_eq!(fake.defaults(), mics("usb", "webcam"));
}

#[test]
fn choosing_another_output_puts_the_previous_defaults_back() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = start(&fake, &settings);

    engine.send(Command::SelectOutput("speakers".into()));

    assert_eq!(fake.defaults(), mics("usb", "webcam"));
    assert!(!engine.state().default_mic);
}

#[test]
fn a_default_the_user_changed_meanwhile_is_left_alone() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = start(&fake, &settings);
    fake.set_defaults("webcam", "cable-mic");

    engine.quit();

    assert_eq!(fake.defaults(), mics("webcam", "webcam"));
}

#[test]
fn a_disconnected_microphone_does_not_hand_apps_another_one() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    let mut engine = start(&fake, &settings);

    fake.unplug("usb");
    engine.send(Command::SelectInput("usb".into()));
    engine.send(Command::Refresh);

    assert_eq!(fake.defaults(), mics("cable-mic", "cable-mic"));
}

#[test]
fn a_refused_change_tells_the_user_what_to_select() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    fake.refuse_defaults();

    let engine = start(&fake, &settings);

    let state = engine.state();
    assert!(!state.default_mic);
    assert!(state.warning.unwrap().contains("CABLE Output"));
}

#[test]
fn uninstalling_restores_the_defaults_without_opening_audio() {
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    drop(start(&fake, &settings));

    hushy_engine::restore_default_mic(fake.clone(), settings.path());

    assert_eq!(fake.defaults(), mics("usb", "webcam"));
    assert!(!fake.is_open("usb"));
}

#[test]
fn with_the_cable_already_the_default_quitting_hands_back_the_chosen_microphone() {
    // VB-CABLE's own installer can leave its microphone as the default.
    let (fake, settings) = (fake(), tempfile::tempdir().unwrap());
    fake.set_defaults("cable-mic", "cable-mic");
    let mut engine = start(&fake, &settings);

    engine.quit();

    assert_eq!(fake.defaults(), mics("usb", "usb"));
}
