//! Global hotkeys: noise cancellation, mute, next preset and bypass while
//! another app has the focus. The engine keeps the keys and asks the system
//! for them; the app only passes the keys pressed back.

mod support;

use hushy_engine::{Command, Engine, Hotkey, HotkeyAction};
use support::*;

/// An engine passing `usb` to the virtual cable, holding its hotkeys.
fn running(fake: &FakeDevices, settings: &tempfile::TempDir, keyboard: &FakeHotkeys) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.use_hotkeys(keyboard.clone());
    select(&mut engine, "usb", "cable");
    engine
}

fn hotkey(engine: &Engine, action: HotkeyAction) -> Hotkey {
    let state = engine.state();
    state
        .hotkeys
        .into_iter()
        .find(|h| h.action == action)
        .unwrap()
}

fn set(engine: &mut Engine, action: HotkeyAction, keys: &str) {
    engine.send(Command::SetHotkey {
        action,
        keys: keys.into(),
    });
}

fn press(engine: &mut Engine, keys: &str) {
    engine.send(Command::PressHotkey(keys.into()));
}

#[test]
fn the_defaults_are_the_ones_in_the_spec_and_all_work() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let engine = running(&fake, &settings, &keyboard);

    let keys: Vec<_> = engine
        .state()
        .hotkeys
        .iter()
        .map(|h| (h.action, h.keys.clone()))
        .collect();
    assert_eq!(
        keys,
        [
            (HotkeyAction::Noise, "Ctrl+Alt+N".to_string()),
            (HotkeyAction::Mute, "Ctrl+Alt+M".into()),
            (HotkeyAction::NextPreset, "Ctrl+Alt+P".into()),
            (HotkeyAction::Bypass, "Ctrl+Alt+B".into()),
        ]
    );
    assert!(engine.state().hotkeys.iter().all(|h| h.available));
    assert_eq!(
        keyboard.registered(),
        ["Ctrl+Alt+B", "Ctrl+Alt+M", "Ctrl+Alt+N", "Ctrl+Alt+P"]
    );
    assert_eq!(engine.state().hotkey_problem, None);
}

#[test]
fn the_noise_hotkey_switches_noise_cancellation() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    let before = engine.state().noise;

    press(&mut engine, "Ctrl+Alt+N");
    assert_eq!(engine.state().noise, !before);

    press(&mut engine, "Ctrl+Alt+N");
    assert_eq!(engine.state().noise, before);
}

#[test]
fn the_mute_hotkey_mutes_and_unmutes_so_apps_hear_silence() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    press(&mut engine, "Ctrl+Alt+M");
    assert!(engine.state().mute);
    let heard = run(&fake, ("usb", 1), ("cable", 1), &ramp(BLOCK * 10));
    assert!(heard.iter().skip(BLOCK * 2).all(|&s| s == 0.0));

    press(&mut engine, "Ctrl+Alt+M");
    assert!(!engine.state().mute);
}

#[test]
fn the_bypass_hotkey_switches_bypass() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    press(&mut engine, "Ctrl+Alt+B");
    assert!(engine.state().bypass);

    press(&mut engine, "Ctrl+Alt+B");
    assert!(!engine.state().bypass);
}

#[test]
fn the_next_preset_hotkey_moves_to_the_next_preset_and_back_to_the_first() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    engine.send(Command::CreatePreset);
    let presets: Vec<_> = engine
        .state()
        .presets
        .iter()
        .map(|p| p.id.clone())
        .collect();
    engine.send(Command::SelectPreset(presets[0].clone()));

    press(&mut engine, "Ctrl+Alt+P");
    assert_eq!(engine.state().preset.as_ref(), Some(&presets[1]));

    press(&mut engine, "Ctrl+Alt+P");
    assert_eq!(engine.state().preset.as_ref(), Some(&presets[0]));
}

#[test]
fn keys_that_belong_to_no_action_do_nothing() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    let before = engine.state();

    press(&mut engine, "Ctrl+Alt+X");

    assert_eq!(engine.state(), before);
}

#[test]
fn a_hotkey_can_be_changed_and_the_old_keys_are_given_back() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    set(&mut engine, HotkeyAction::Mute, "Ctrl+Shift+F9");

    assert_eq!(hotkey(&engine, HotkeyAction::Mute).keys, "Ctrl+Shift+F9");
    assert!(keyboard.registered().contains(&"Ctrl+Shift+F9".to_string()));
    assert!(!keyboard.registered().contains(&"Ctrl+Alt+M".to_string()));
    press(&mut engine, "Ctrl+Alt+M");
    assert!(!engine.state().mute);
    press(&mut engine, "Ctrl+Shift+F9");
    assert!(engine.state().mute);
}

#[test]
fn every_hotkey_can_be_changed() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    let new = [
        (HotkeyAction::Noise, "Alt+1"),
        (HotkeyAction::Mute, "Alt+2"),
        (HotkeyAction::NextPreset, "Alt+3"),
        (HotkeyAction::Bypass, "Alt+4"),
    ];

    for (action, keys) in new {
        set(&mut engine, action, keys);
    }

    for (action, keys) in new {
        assert_eq!(hotkey(&engine, action).keys, keys);
    }
    assert_eq!(keyboard.registered(), ["Alt+1", "Alt+2", "Alt+3", "Alt+4"]);
}

#[test]
fn keys_are_written_the_same_way_whatever_order_they_come_in() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    set(&mut engine, HotkeyAction::Bypass, "shift+super+alt+ctrl+k");

    assert_eq!(
        hotkey(&engine, HotkeyAction::Bypass).keys,
        "Ctrl+Alt+Shift+Super+K"
    );
}

#[test]
fn a_changed_hotkey_is_remembered_after_a_restart() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    set(&mut engine, HotkeyAction::Noise, "Ctrl+Alt+F1");
    drop(engine);
    let keyboard = FakeHotkeys::default();

    let engine = running(&fake, &settings, &keyboard);

    assert_eq!(hotkey(&engine, HotkeyAction::Noise).keys, "Ctrl+Alt+F1");
    assert!(keyboard.registered().contains(&"Ctrl+Alt+F1".to_string()));
}

#[test]
fn keys_of_another_hushy_hotkey_are_refused_and_the_old_ones_keep_working() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    set(&mut engine, HotkeyAction::Bypass, "Ctrl+Alt+M");

    assert_eq!(hotkey(&engine, HotkeyAction::Bypass).keys, "Ctrl+Alt+B");
    assert_eq!(hotkey(&engine, HotkeyAction::Mute).keys, "Ctrl+Alt+M");
    assert_eq!(
        engine.state().hotkey_problem.as_deref(),
        Some("! Ctrl+Alt+M is already the Mute mic hotkey. Choose different keys.")
    );
    press(&mut engine, "Ctrl+Alt+B");
    assert!(engine.state().bypass);
    press(&mut engine, "Ctrl+Alt+M");
    assert!(engine.state().mute);
}

#[test]
fn keys_another_app_holds_are_refused_and_the_old_ones_keep_working() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    keyboard.take("Ctrl+Alt+K");

    set(&mut engine, HotkeyAction::Bypass, "Ctrl+Alt+K");

    let bypass = hotkey(&engine, HotkeyAction::Bypass);
    assert_eq!(bypass.keys, "Ctrl+Alt+B");
    assert!(bypass.available);
    assert!(keyboard.registered().contains(&"Ctrl+Alt+B".to_string()));
    assert_eq!(
        engine.state().hotkey_problem.as_deref(),
        Some("! Ctrl+Alt+K is used by another app. Choose different keys.")
    );
    press(&mut engine, "Ctrl+Alt+B");
    assert!(engine.state().bypass);
}

#[test]
fn keys_without_ctrl_alt_or_win_are_refused() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    for keys in [
        "N",
        "Shift+N",
        "Ctrl+Alt",
        "Ctrl+Alt+Nope",
        "",
        "Ctrl+Alt+N+M",
    ] {
        set(&mut engine, HotkeyAction::Noise, keys);

        assert_eq!(
            hotkey(&engine, HotkeyAction::Noise).keys,
            "Ctrl+Alt+N",
            "{keys}"
        );
        let problem = engine.state().hotkey_problem.unwrap();
        assert!(problem.starts_with("! "), "{keys}: {problem}");
    }
}

#[test]
fn a_refusal_is_cleared_by_the_next_change() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    set(&mut engine, HotkeyAction::Bypass, "Ctrl+Alt+M");

    set(&mut engine, HotkeyAction::Bypass, "Ctrl+Alt+J");

    assert_eq!(engine.state().hotkey_problem, None);
    assert_eq!(hotkey(&engine, HotkeyAction::Bypass).keys, "Ctrl+Alt+J");
}

#[test]
fn a_hotkey_another_app_holds_at_start_is_shown_as_not_available() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    keyboard.take("Ctrl+Alt+B");

    let mut engine = running(&fake, &settings, &keyboard);

    let bypass = hotkey(&engine, HotkeyAction::Bypass);
    assert_eq!(bypass.keys, "Ctrl+Alt+B");
    assert!(!bypass.available);
    assert!(hotkey(&engine, HotkeyAction::Mute).available);
    assert_eq!(
        engine.state().hotkey_problem.as_deref(),
        Some("! Ctrl+Alt+B is used by another app. Choose different keys.")
    );
    // The others still work.
    press(&mut engine, "Ctrl+Alt+M");
    assert!(engine.state().mute);
}

#[test]
fn several_hotkeys_not_available_are_all_named() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    keyboard.take("Ctrl+Alt+N");
    keyboard.take("Ctrl+Alt+B");

    let engine = running(&fake, &settings, &keyboard);

    assert_eq!(
        engine.state().hotkey_problem.as_deref(),
        Some("! Ctrl+Alt+N and Ctrl+Alt+B are used by other apps. Choose different keys.")
    );
}

#[test]
fn choosing_other_keys_for_a_hotkey_not_available_fixes_it() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    keyboard.take("Ctrl+Alt+B");
    let mut engine = running(&fake, &settings, &keyboard);

    set(&mut engine, HotkeyAction::Bypass, "Ctrl+Alt+V");

    assert!(hotkey(&engine, HotkeyAction::Bypass).available);
    assert_eq!(engine.state().hotkey_problem, None);
    press(&mut engine, "Ctrl+Alt+V");
    assert!(engine.state().bypass);
}

#[test]
fn choosing_the_same_keys_again_tries_them_again() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    keyboard.take("Ctrl+Alt+B");
    let mut engine = running(&fake, &settings, &keyboard);
    keyboard.release("Ctrl+Alt+B");

    set(&mut engine, HotkeyAction::Bypass, "Ctrl+Alt+B");

    assert!(hotkey(&engine, HotkeyAction::Bypass).available);
    assert_eq!(engine.state().hotkey_problem, None);
    assert!(keyboard.registered().contains(&"Ctrl+Alt+B".to_string()));
}

#[test]
fn while_new_keys_are_recorded_a_hushy_hotkey_is_taken_as_the_new_keys() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    engine.send(Command::RecordHotkey(Some(HotkeyAction::Bypass)));
    press(&mut engine, "Ctrl+Alt+M");

    // Refused, and the press does not mute.
    assert!(!engine.state().mute);
    assert_eq!(hotkey(&engine, HotkeyAction::Bypass).keys, "Ctrl+Alt+B");
    assert!(engine.state().hotkey_problem.is_some());
    assert_eq!(engine.state().recording_hotkey, None);
    // Recording has ended, so the next press mutes.
    press(&mut engine, "Ctrl+Alt+M");
    assert!(engine.state().mute);
}

#[test]
fn while_new_keys_are_recorded_its_own_keys_keep_it_as_it_is() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);

    engine.send(Command::RecordHotkey(Some(HotkeyAction::Bypass)));
    assert_eq!(engine.state().recording_hotkey, Some(HotkeyAction::Bypass));
    press(&mut engine, "Ctrl+Alt+B");

    assert!(!engine.state().bypass);
    assert_eq!(hotkey(&engine, HotkeyAction::Bypass).keys, "Ctrl+Alt+B");
    assert_eq!(engine.state().hotkey_problem, None);
    assert_eq!(engine.state().recording_hotkey, None);
}

#[test]
fn cancelling_a_recording_lets_the_hotkeys_act_again() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    engine.send(Command::RecordHotkey(Some(HotkeyAction::Bypass)));

    engine.send(Command::RecordHotkey(None));
    press(&mut engine, "Ctrl+Alt+M");

    assert!(engine.state().mute);
}

#[test]
fn a_hotkey_changed_from_the_window_ends_the_recording() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    engine.send(Command::RecordHotkey(Some(HotkeyAction::Bypass)));

    set(&mut engine, HotkeyAction::Bypass, "Ctrl+Alt+J");

    assert_eq!(engine.state().recording_hotkey, None);
}

#[test]
fn unknown_or_damaged_hotkeys_in_the_settings_file_lose_nothing_else() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    engine.send(Command::SetMute(true));
    drop(engine);
    let path = settings.path().join("settings.json");
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    file["hotkeys"] = serde_json::json!({
        "mute": "Ctrl+Alt+F2",
        "push_to_talk": "Ctrl+Alt+T",
        "bypass": 5,
    });
    std::fs::write(&path, file.to_string()).unwrap();

    let mut engine = Engine::new(fake.clone(), settings.path());

    let state = engine.state();
    assert_eq!(state.input.unwrap().id, "usb");
    assert!(state.mute);
    assert_eq!(hotkey(&engine, HotkeyAction::Mute).keys, "Ctrl+Alt+F2");
    assert_eq!(hotkey(&engine, HotkeyAction::Bypass).keys, "Ctrl+Alt+B");
    // A newer version's hotkey is kept when the file is written again.
    set(&mut engine, HotkeyAction::Noise, "Ctrl+Alt+F3");
    let file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(file["hotkeys"]["push_to_talk"], "Ctrl+Alt+T");
    assert_eq!(file["hotkeys"]["noise"], "Ctrl+Alt+F3");
}

#[test]
fn hotkeys_that_are_not_a_list_of_keys_lose_nothing_else() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    engine.send(Command::SetMute(true));
    drop(engine);
    let path = settings.path().join("settings.json");
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    file["hotkeys"] = serde_json::json!(["Ctrl+Alt+N"]);
    std::fs::write(&path, file.to_string()).unwrap();

    let engine = Engine::new(fake.clone(), settings.path());

    assert_eq!(engine.state().input.unwrap().id, "usb");
    assert!(engine.state().mute);
    assert_eq!(hotkey(&engine, HotkeyAction::Noise).keys, "Ctrl+Alt+N");
}

#[test]
fn an_unreadable_saved_hotkey_falls_back_to_its_default() {
    let (fake, settings, keyboard) = (
        FakeDevices::standard(),
        flat_settings(),
        FakeHotkeys::default(),
    );
    let mut engine = running(&fake, &settings, &keyboard);
    set(&mut engine, HotkeyAction::Mute, "Ctrl+Alt+F2");
    drop(engine);
    let path = settings.path().join("settings.json");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("Ctrl+Alt+F2", "Ctrl+Nonsense")).unwrap();

    let engine = running(&fake, &settings, &FakeHotkeys::default());

    assert_eq!(hotkey(&engine, HotkeyAction::Mute).keys, "Ctrl+Alt+M");
}
