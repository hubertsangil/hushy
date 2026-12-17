//! How the window looks: the theme, high contrast and reduce motion. The
//! engine only remembers them; the window and the tray popup show them.

mod support;

use hushy_engine::{Appearance, Command, Engine, Theme};
use support::*;

fn appearance(engine: &Engine) -> Appearance {
    engine.state().appearance
}

fn settings_file(settings: &tempfile::TempDir) -> serde_json::Value {
    let text = std::fs::read_to_string(settings.path().join("settings.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn write_settings_file(settings: &tempfile::TempDir, file: &serde_json::Value) {
    std::fs::write(settings.path().join("settings.json"), file.to_string()).unwrap();
}

#[test]
fn the_first_start_is_dark_without_high_contrast_or_reduced_motion() {
    let settings = tempfile::tempdir().unwrap();

    let engine = Engine::new(FakeDevices::standard(), settings.path());

    assert_eq!(
        appearance(&engine),
        Appearance {
            theme: Theme::Dark,
            high_contrast: false,
            reduce_motion: false,
        }
    );
}

#[test]
fn each_theme_can_be_chosen() {
    let settings = flat_settings();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());

    for theme in [Theme::Light, Theme::System, Theme::Dark] {
        engine.send(Command::SetTheme(theme));
        assert_eq!(appearance(&engine).theme, theme);
    }
}

#[test]
fn high_contrast_and_reduce_motion_switch_on_and_off_on_their_own() {
    let settings = flat_settings();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());

    engine.send(Command::SetHighContrast(true));
    assert!(appearance(&engine).high_contrast);
    assert!(!appearance(&engine).reduce_motion);

    engine.send(Command::SetReduceMotion(true));
    engine.send(Command::SetHighContrast(false));
    assert!(!appearance(&engine).high_contrast);
    assert!(appearance(&engine).reduce_motion);
}

#[test]
fn the_appearance_is_remembered_after_a_restart() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetTheme(Theme::Light));
    engine.send(Command::SetHighContrast(true));
    engine.send(Command::SetReduceMotion(true));
    drop(engine);

    let engine = Engine::new(fake.clone(), settings.path());

    let expected = Appearance {
        theme: Theme::Light,
        high_contrast: true,
        reduce_motion: true,
    };
    assert_eq!(appearance(&engine), expected);
    assert_eq!(engine.state().input.unwrap().id, "usb");
}

#[test]
fn system_is_remembered_as_system_and_not_as_the_theme_it_shows() {
    let settings = flat_settings();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());
    engine.send(Command::SetTheme(Theme::System));
    drop(engine);

    let engine = Engine::new(FakeDevices::standard(), settings.path());

    assert_eq!(appearance(&engine).theme, Theme::System);
}

#[test]
fn the_appearance_is_the_same_for_every_microphone_and_preset() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetTheme(Theme::Light));
    engine.send(Command::SetReduceMotion(true));

    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::CreatePreset);
    engine.send(Command::NextPreset);

    assert_eq!(appearance(&engine).theme, Theme::Light);
    assert!(appearance(&engine).reduce_motion);
}

#[test]
fn changing_the_appearance_leaves_the_sound_alone() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    let presets = std::fs::read(settings.path().join("presets.json")).unwrap();
    let before = engine.state();

    engine.send(Command::SetTheme(Theme::Light));
    engine.send(Command::SetHighContrast(true));
    engine.send(Command::SetReduceMotion(true));

    let after = engine.state();
    assert_eq!(after.status, before.status);
    assert_eq!(after.preset, before.preset);
    assert_eq!(after.gain_db, before.gain_db);
    assert_eq!(after.eq, before.eq);
    assert_eq!(
        std::fs::read(settings.path().join("presets.json")).unwrap(),
        presets
    );
    assert!(fake.is_open("usb"));
}

#[test]
fn a_settings_file_from_before_themes_loads_with_the_defaults() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetMute(true));
    drop(engine);
    let mut file = settings_file(&settings);
    let saved = file.as_object_mut().unwrap();
    for key in ["theme", "high_contrast", "reduce_motion"] {
        saved.remove(key);
    }
    write_settings_file(&settings, &file);

    let engine = Engine::new(fake.clone(), settings.path());

    let state = engine.state();
    assert_eq!(state.appearance, Appearance::default());
    assert_eq!(state.input.unwrap().id, "usb");
    assert!(state.mute);
}

#[test]
fn an_unknown_theme_in_the_settings_file_reads_as_dark_and_loses_nothing_else() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetHighContrast(true));
    drop(engine);
    let mut file = settings_file(&settings);
    file["theme"] = serde_json::json!("sepia");
    write_settings_file(&settings, &file);

    let engine = Engine::new(fake.clone(), settings.path());

    let state = engine.state();
    assert_eq!(state.appearance.theme, Theme::Dark);
    assert!(state.appearance.high_contrast);
    assert_eq!(state.input.unwrap().id, "usb");
}

#[test]
fn switches_that_are_not_on_or_off_read_as_off_and_lose_nothing_else() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetTheme(Theme::Light));
    drop(engine);
    let mut file = settings_file(&settings);
    file["high_contrast"] = serde_json::json!("yes");
    file["reduce_motion"] = serde_json::json!(1);
    write_settings_file(&settings, &file);

    let engine = Engine::new(fake.clone(), settings.path());

    let state = engine.state();
    assert_eq!(state.appearance.theme, Theme::Light);
    assert!(!state.appearance.high_contrast);
    assert!(!state.appearance.reduce_motion);
    assert_eq!(state.input.unwrap().id, "usb");
}

#[test]
fn the_theme_is_written_in_words_in_the_settings_file() {
    let settings = flat_settings();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());

    engine.send(Command::SetTheme(Theme::System));
    engine.send(Command::SetReduceMotion(true));

    let file = settings_file(&settings);
    assert_eq!(file["theme"], "system");
    assert_eq!(file["high_contrast"], false);
    assert_eq!(file["reduce_motion"], true);
}

#[test]
fn appearance_commands_come_from_the_window_as_json() {
    let commands: Vec<Command> = serde_json::from_str(
        r#"[
            { "type": "set_theme", "value": "light" },
            { "type": "set_high_contrast", "value": true },
            { "type": "set_reduce_motion", "value": true }
        ]"#,
    )
    .unwrap();
    let settings = flat_settings();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());

    for command in commands {
        engine.send(command);
    }

    let state = serde_json::to_value(engine.state()).unwrap();
    assert_eq!(
        state["appearance"],
        serde_json::json!({ "theme": "light", "high_contrast": true, "reduce_motion": true })
    );
}
