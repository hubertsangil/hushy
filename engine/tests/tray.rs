//! The tray icon: on, muted, bypass or error, decided by the engine so that
//! every window shows the same thing.

mod support;

use hushy_engine::{Command, Engine, TrayIcon};
use support::*;

/// An engine passing `usb` to the virtual cable.
fn running(fake: &FakeDevices, settings: &tempfile::TempDir) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine
}

#[test]
fn running_audio_shows_on() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let engine = running(&fake, &settings);

    assert_eq!(engine.state().tray, TrayIcon::On);
}

#[test]
fn noise_cancellation_off_still_shows_on() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = running(&fake, &settings);

    engine.send(Command::SetNoise(false));

    assert_eq!(engine.state().tray, TrayIcon::On);
}

#[test]
fn muting_shows_muted_and_unmuting_shows_on_again() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = running(&fake, &settings);

    engine.send(Command::SetMute(true));
    assert_eq!(engine.state().tray, TrayIcon::Muted);

    engine.send(Command::SetMute(false));
    assert_eq!(engine.state().tray, TrayIcon::On);
}

#[test]
fn bypass_shows_bypass() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = running(&fake, &settings);

    engine.send(Command::SetBypass(true));

    assert_eq!(engine.state().tray, TrayIcon::Bypass);
}

#[test]
fn muted_wins_over_bypass_as_it_does_for_the_sound() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = running(&fake, &settings);

    engine.send(Command::SetBypass(true));
    engine.send(Command::SetMute(true));

    assert_eq!(engine.state().tray, TrayIcon::Muted);
}

#[test]
fn a_disconnected_microphone_shows_error_even_while_muted() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = running(&fake, &settings);
    engine.send(Command::SetMute(true));

    fake.unplug("usb");
    engine.send(Command::Watch);

    assert_eq!(engine.state().tray, TrayIcon::Error);
}

#[test]
fn a_reconnected_microphone_shows_the_state_again() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = running(&fake, &settings);
    engine.send(Command::SetBypass(true));
    fake.unplug("usb");
    engine.send(Command::Watch);

    fake.plug_input("usb", "USB Microphone");
    engine.send(Command::Watch);

    assert_eq!(engine.state().tray, TrayIcon::Bypass);
}

#[test]
fn no_microphone_chosen_yet_shows_error() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());

    let engine = Engine::new(fake.clone(), settings.path());

    assert_eq!(engine.state().tray, TrayIcon::Error);
}

#[test]
fn a_missing_virtual_cable_shows_error_even_with_audio_running() {
    let fake = FakeDevices::default();
    fake.plug_input("usb", "USB Microphone");
    fake.plug_output("speakers", "Speakers");
    let settings = flat_settings();
    let mut engine = Engine::new(fake.clone(), settings.path());

    select(&mut engine, "usb", "speakers");

    assert_eq!(engine.state().tray, TrayIcon::Error);
}

#[test]
fn after_quitting_the_icon_shows_error_as_no_audio_runs() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = running(&fake, &settings);

    engine.quit();

    assert_eq!(engine.state().tray, TrayIcon::Error);
}
