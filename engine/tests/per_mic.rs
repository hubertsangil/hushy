mod support;

use std::fs;
use std::path::{Path, PathBuf};

use hushy_engine::{Command, Engine, State};
use support::*;

/// The values each test sets, read back as one.
fn tuning(state: &State) -> (bool, f32, f32, f32) {
    (state.noise, state.gain_db, state.tone, state.eq[2].gain_db)
}

fn tune(engine: &mut Engine, noise: bool, gain_db: f32, tone: f32) {
    engine.send(Command::SetNoise(noise));
    engine.send(Command::SetGain(gain_db));
    engine.send(Command::SetTone(tone));
}

/// The files kept for each microphone.
fn mic_files(settings: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(settings.join("mics"))
        .map(|entries| entries.map(|e| e.unwrap().path()).collect())
        .unwrap_or_default();
    files.retain(|f| f.extension().is_some_and(|e| e == "json"));
    files.sort();
    files
}

#[test]
fn each_microphone_keeps_its_own_settings() {
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());
    select(&mut engine, "usb", "cable");
    tune(&mut engine, false, 6.0, 40.0);

    engine.send(Command::SelectInput("webcam".into()));
    tune(&mut engine, true, -3.0, -20.0);

    engine.send(Command::SelectInput("usb".into()));
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
    engine.send(Command::SelectInput("webcam".into()));
    assert_eq!(tuning(&engine.state()), (true, -3.0, -20.0, 0.0));
}

#[test]
fn settings_are_saved_in_a_file_for_each_microphone() {
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetGain(6.0));
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SetGain(-3.0));

    let files = mic_files(settings.path());

    assert_eq!(files.len(), 2);
    let text: Vec<String> = files
        .iter()
        .map(|f| fs::read_to_string(f).unwrap())
        .collect();
    assert!(
        text.iter()
            .any(|t| t.contains("\"usb\"") && !t.contains("\"webcam\""))
    );
    assert!(
        text.iter()
            .any(|t| t.contains("\"webcam\"") && !t.contains("\"usb\""))
    );
}

#[test]
fn a_microphone_used_for_the_first_time_keeps_the_settings_in_use() {
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());
    select(&mut engine, "usb", "cable");
    tune(&mut engine, false, 6.0, 40.0);

    engine.send(Command::SelectInput("webcam".into()));

    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
}

#[test]
fn the_selected_microphones_settings_come_back_after_a_restart() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "webcam", "cable");
    tune(&mut engine, true, -3.0, -20.0);
    engine.send(Command::SelectInput("usb".into()));
    tune(&mut engine, false, 6.0, 40.0);
    drop(engine);

    let mut engine = Engine::new(fake, settings.path());
    assert_eq!(engine.state().input.unwrap().id, "usb");
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));

    engine.send(Command::SelectInput("webcam".into()));
    assert_eq!(tuning(&engine.state()), (true, -3.0, -20.0, 0.0));
}

#[test]
fn the_audio_follows_the_settings_of_the_selected_microphone() {
    let settings = flat_settings();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetNoise(false));
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SetNoise(true));

    engine.send(Command::SelectInput("usb".into()));

    // With noise cancellation off and nothing else changed, the voice is untouched.
    let signal = ramp(BLOCK * 10);
    let heard = run(&fake, ("usb", 1), ("cable", 1), &signal);
    let (_, audio) = after_silence(&heard);
    assert!(!audio.is_empty());
    assert_eq!(audio, &signal[..audio.len()]);
}

#[test]
fn mute_stays_on_when_the_microphone_changes() {
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(FakeDevices::standard(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SelectInput("usb".into()));
    engine.send(Command::SetMute(true));

    engine.send(Command::SelectInput("webcam".into()));

    assert!(engine.state().mute);
}

#[test]
fn an_interrupted_write_leaves_the_previous_settings_intact() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetGain(6.0));
    let [file] = &mic_files(settings.path())[..] else {
        panic!("one file for one microphone");
    };
    // A write that cannot finish: the place it writes to first is taken.
    let partial = PathBuf::from(format!("{}.partial", file.display()));
    fs::create_dir(&partial).unwrap();
    let previous = fs::read(file).unwrap();

    engine.send(Command::SetGain(12.0));

    assert!(engine.state().warning.is_some());
    assert_eq!(fs::read(file).unwrap(), previous);
    // Kept with the chosen devices until the file can be written.
    drop(engine);
    let mut engine = Engine::new(fake.clone(), settings.path());
    assert_eq!(engine.state().gain_db, 12.0);

    fs::remove_dir(&partial).unwrap();
    engine.send(Command::SetGain(9.0));
    drop(engine);
    let engine = Engine::new(fake, settings.path());
    assert_eq!(engine.state().gain_db, 9.0);
}

#[test]
fn an_interrupted_write_with_nothing_kept_beside_it_leaves_the_previous_file() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetGain(6.0));
    let [file] = &mic_files(settings.path())[..] else {
        panic!("one file for one microphone");
    };
    // Neither file can be written: what was saved last must still load.
    fs::create_dir(PathBuf::from(format!("{}.partial", file.display()))).unwrap();
    fs::create_dir(settings.path().join("settings.json.partial")).unwrap();
    fs::create_dir(settings.path().join("presets.json.partial")).unwrap();

    engine.send(Command::SetGain(12.0));

    assert!(engine.state().warning.is_some());
    drop(engine);
    let engine = Engine::new(fake, settings.path());
    assert_eq!(engine.state().gain_db, 6.0);
}

#[test]
fn a_half_written_file_left_by_a_sudden_stop_is_ignored() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetGain(6.0));
    drop(engine);
    let [file] = &mic_files(settings.path())[..] else {
        panic!("one file for one microphone");
    };
    fs::write(format!("{}.partial", file.display()), "{ \"mic\": \"us").unwrap();
    fs::write(settings.path().join("settings.json.partial"), "{ \"inp").unwrap();

    let mut engine = Engine::new(fake, settings.path());

    assert_eq!(engine.state().input.unwrap().id, "usb");
    assert_eq!(engine.state().gain_db, 6.0);
    // And the next write replaces it.
    engine.send(Command::SetGain(3.0));
    assert!(engine.state().warning.is_none());
}

#[test]
fn an_interrupted_write_of_the_chosen_devices_keeps_the_previous_choice() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    fs::create_dir(settings.path().join("settings.json.partial")).unwrap();

    engine.send(Command::SelectOutput("speakers".into()));

    assert!(engine.state().warning.is_some());
    drop(engine);
    let engine = Engine::new(fake, settings.path());
    assert_eq!(engine.state().output.unwrap().id, "cable");
}

const OLD_SETTINGS: &str = r#"{
    "input": { "id": "usb", "name": "USB Microphone" },
    "output": { "id": "cable", "name": "CABLE Input" },
    "noise": false,
    "mute": true,
    "gain_db": 6.0,
    "tone": 40.0
}"#;

#[test]
fn the_single_settings_file_of_earlier_versions_goes_to_its_microphone() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    fs::write(settings.path().join("settings.json"), OLD_SETTINGS).unwrap();

    let mut engine = Engine::new(fake.clone(), settings.path());
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
    assert!(engine.state().mute);
    engine.send(Command::SelectInput("webcam".into()));
    tune(&mut engine, true, -3.0, -20.0);
    engine.send(Command::SelectInput("usb".into()));
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
    drop(engine);

    // Moved, not only read: two more starts still find it.
    drop(Engine::new(fake.clone(), settings.path()));
    let mut engine = Engine::new(fake, settings.path());
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
    assert!(engine.state().mute);
    engine.send(Command::SelectInput("webcam".into()));
    assert_eq!(tuning(&engine.state()), (true, -3.0, -20.0, 0.0));
}

#[test]
fn the_moved_settings_are_kept_even_if_nothing_changes_before_a_restart() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    fs::write(settings.path().join("settings.json"), OLD_SETTINGS).unwrap();
    drop(Engine::new(fake.clone(), settings.path()));

    assert_eq!(mic_files(settings.path()).len(), 1);
    let engine = Engine::new(fake, settings.path());
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
}

#[test]
fn old_settings_are_kept_while_the_microphone_file_cannot_be_written() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    fs::write(settings.path().join("settings.json"), OLD_SETTINGS).unwrap();
    // A file where the folder of microphone files must go.
    let blocker = settings.path().join("mics");
    fs::write(&blocker, "").unwrap();

    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetMute(false));
    drop(engine);
    let engine = Engine::new(fake.clone(), settings.path());
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
    drop(engine);

    fs::remove_file(&blocker).unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    assert_eq!(tuning(&engine.state()), (false, 6.0, 40.0, 0.0));
    engine.send(Command::SetGain(3.0));
    drop(engine);
    let engine = Engine::new(fake, settings.path());
    assert_eq!(tuning(&engine.state()), (false, 3.0, 40.0, 0.0));
    assert_eq!(mic_files(settings.path()).len(), 1);
}

#[test]
fn old_settings_with_no_microphone_go_to_the_first_one_selected() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let old = r#"{ "input": null, "output": null, "noise": false, "gain_db": 6.0 }"#;
    fs::write(settings.path().join("settings.json"), old).unwrap();

    let engine = Engine::new(fake.clone(), settings.path());
    assert_eq!((engine.state().noise, engine.state().gain_db), (false, 6.0));
    drop(engine);
    let mut engine = Engine::new(fake, settings.path());
    engine.send(Command::SelectInput("webcam".into()));

    assert_eq!((engine.state().noise, engine.state().gain_db), (false, 6.0));
}

#[test]
fn settings_made_with_no_microphone_are_kept_after_a_restart() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::default();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetGain(-5.0));
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert_eq!(engine.state().gain_db, -5.0);
}

#[test]
fn a_damaged_microphone_file_keeps_the_settings_in_use() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "webcam", "cable");
    engine.send(Command::SelectInput("usb".into()));
    engine.send(Command::SetGain(6.0));
    for file in mic_files(settings.path()) {
        if fs::read_to_string(&file).unwrap().contains("\"webcam\"") {
            fs::write(file, "{ not json").unwrap();
        }
    }

    engine.send(Command::SelectInput("webcam".into()));

    assert_eq!(engine.state().gain_db, 6.0);
    assert_eq!(engine.state().input.unwrap().id, "webcam");
}
