//! Presets: saved sets of processing settings the user switches between.

mod support;

use std::fs;

use hushy_engine::{Band, Command, Engine, FilterType, State};
use support::*;

fn names(state: &State) -> Vec<String> {
    state.presets.iter().map(|p| p.name.clone()).collect()
}

/// The id of the preset with this name.
fn id(state: &State, name: &str) -> String {
    let preset = state.presets.iter().find(|p| p.name == name);
    preset
        .unwrap_or_else(|| panic!("no preset {name}"))
        .id
        .clone()
}

/// The name of the preset in use.
fn in_use(state: &State) -> String {
    let id = state.preset.clone().expect("a preset in use");
    let preset = state.presets.iter().find(|p| p.id == id);
    preset.expect("the preset in use is listed").name.clone()
}

fn running(fake: &FakeDevices, settings: &tempfile::TempDir) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine
}

fn setup() -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let engine = running(&fake, &settings);
    (fake, settings, engine)
}

fn sine(frequency: f32, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|n| 0.1 * (std::f32::consts::TAU * frequency * n as f32 / RATE as f32).sin())
        .collect()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| f32::max(peak, s.abs()))
}

/// How much louder `frequency` comes out than it goes in, in dB.
fn change_db(fake: &FakeDevices, frequency: f32) -> f32 {
    let signal = sine(frequency, BLOCK * 60);
    let heard = run(fake, ("usb", 1), ("speakers", 1), &signal);
    // Past the filters settling.
    20.0 * (peak(&heard[BLOCK * 30..]) / peak(&signal)).log10()
}

#[test]
fn the_first_preset_is_noise_cancellation_with_6_db_gain_and_a_cut_at_6_khz() {
    let (_fake, _settings, engine) = setup();

    let state = engine.state();

    assert_eq!(state.presets.len(), 1);
    assert_eq!(in_use(&state), state.presets[0].name);
    assert!(state.noise);
    assert_eq!(
        (state.gain_db, state.gain_on, state.eq_on),
        (6.0, true, true)
    );
    let cut = Band {
        kind: FilterType::Peak,
        frequency: 6000.0,
        gain_db: -7.0,
        q: 0.71,
    };
    assert_eq!(state.eq.iter().filter(|&&b| b == cut).count(), 1);
    // The rest of the bands stay flat.
    assert!(
        state
            .eq
            .iter()
            .filter(|&&b| b != cut)
            .all(|b| b.gain_db == 0.0)
    );
}

#[test]
fn the_first_preset_is_what_the_microphone_sounds_like() {
    let (fake, _settings, mut engine) = setup();
    // Noise cancellation alone would change the sine too much to measure.
    engine.send(Command::SetNoise(false));

    let low = change_db(&fake, 200.0);
    let cut = change_db(&fake, 6000.0);

    assert!((low - 6.0).abs() < 0.5, "200 Hz changed by {low} dB");
    assert!((cut - -1.0).abs() < 0.5, "6 kHz changed by {cut} dB");
}

#[test]
fn a_new_preset_keeps_the_sound_in_use_and_is_selected() {
    let (_fake, _settings, mut engine) = setup();
    engine.send(Command::SetGain(-3.0));
    let first = in_use(&engine.state());

    engine.send(Command::CreatePreset);

    let state = engine.state();
    assert_eq!(names(&state), [first, "New preset".into()]);
    assert_eq!(in_use(&state), "New preset");
    assert_eq!(state.gain_db, -3.0);
}

#[test]
fn presets_never_share_a_name() {
    let (_fake, _settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    engine.send(Command::CreatePreset);

    let state = engine.state();
    assert_eq!(names(&state)[1..], ["New preset", "New preset 2"]);

    let first = state.presets[0].name.clone();
    engine.send(Command::RenamePreset {
        id: id(&state, "New preset 2"),
        name: format!("  {}  ", first.to_lowercase()),
    });
    assert_eq!(
        names(&engine.state())[2],
        format!("{} 2", first.to_lowercase())
    );
}

#[test]
fn a_preset_can_be_renamed() {
    let (_fake, _settings, mut engine) = setup();
    let state = engine.state();
    let first = state.presets[0].id.clone();

    engine.send(Command::RenamePreset {
        id: first.clone(),
        name: "  Calls at night ".into(),
    });
    assert_eq!(names(&engine.state()), ["Calls at night"]);

    // A name of only spaces is no name: the old one stays.
    engine.send(Command::RenamePreset {
        id: first,
        name: "   ".into(),
    });
    assert_eq!(names(&engine.state()), ["Calls at night"]);
}

#[test]
fn renaming_keeps_the_sound_and_the_selection() {
    let (_fake, _settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    let state = engine.state();

    engine.send(Command::RenamePreset {
        id: state.presets[0].id.clone(),
        name: "Gaming".into(),
    });

    let renamed = engine.state();
    assert_eq!(in_use(&renamed), "New preset");
    assert_eq!(renamed.gain_db, state.gain_db);
}

#[test]
fn a_duplicate_comes_after_its_preset_and_leaves_the_sound_alone() {
    let (_fake, _settings, mut engine) = setup();
    let first = engine.state().presets[0].clone();
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-10.0));

    engine.send(Command::DuplicatePreset(first.id.clone()));

    let state = engine.state();
    let copy = format!("{} copy", first.name);
    assert_eq!(
        names(&state),
        [first.name.clone(), copy.clone(), "New preset".into()]
    );
    assert_eq!(in_use(&state), "New preset");
    assert_eq!(state.gain_db, -10.0);

    // The copy holds the sound of the preset it was made from.
    engine.send(Command::SelectPreset(id(&state, &copy)));
    assert_eq!(engine.state().gain_db, 6.0);
}

#[test]
fn selecting_a_preset_changes_the_sound() {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetNoise(false));
    let first = in_use(&engine.state());
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(0.0));
    for index in 0..5 {
        engine.send(Command::ResetBand(index));
    }

    engine.send(Command::SelectPreset(id(&engine.state(), &first)));
    assert_eq!(in_use(&engine.state()), first);
    assert!((change_db(&fake, 200.0) - 6.0).abs() < 0.5);

    engine.send(Command::SelectPreset(id(&engine.state(), "New preset")));
    assert_eq!(in_use(&engine.state()), "New preset");
    assert!(change_db(&fake, 200.0).abs() < 0.1);
}

#[test]
fn changes_are_kept_in_the_preset_in_use() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-4.0));
    engine.send(Command::SetGateOn(true));

    engine.send(Command::SelectPreset(id(&engine.state(), &first)));
    assert_eq!(engine.state().gain_db, 6.0);
    assert!(!engine.state().gate_on);
    engine.send(Command::SelectPreset(id(&engine.state(), "New preset")));

    let state = engine.state();
    assert_eq!(state.gain_db, -4.0);
    assert!(state.gate_on);
}

#[test]
fn deleting_the_preset_in_use_moves_to_the_first_preset() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-4.0));

    engine.send(Command::DeletePreset(id(&engine.state(), "New preset")));

    let state = engine.state();
    assert_eq!(names(&state), std::slice::from_ref(&first));
    assert_eq!(in_use(&state), first);
    assert_eq!(state.gain_db, 6.0);
}

#[test]
fn deleting_another_preset_leaves_the_sound_alone() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-4.0));

    engine.send(Command::DeletePreset(id(&engine.state(), &first)));

    let state = engine.state();
    assert_eq!(names(&state), ["New preset"]);
    assert_eq!(in_use(&state), "New preset");
    assert_eq!(state.gain_db, -4.0);
}

#[test]
fn the_last_preset_cannot_be_deleted() {
    let (_fake, _settings, mut engine) = setup();
    let before = engine.state();

    engine.send(Command::DeletePreset(before.presets[0].id.clone()));

    assert_eq!(engine.state().presets, before.presets);
    assert_eq!(engine.state().preset, before.preset);
}

#[test]
fn a_deleted_preset_is_gone_after_a_restart() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    engine.send(Command::DeletePreset(id(&engine.state(), "New preset")));
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert_eq!(engine.state().presets.len(), 1);
}

#[test]
fn next_preset_goes_through_them_in_order() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::CreatePreset);
    engine.send(Command::CreatePreset);

    let mut seen = Vec::new();
    for _ in 0..3 {
        engine.send(Command::NextPreset);
        seen.push(in_use(&engine.state()));
    }

    assert_eq!(seen, [first, "New preset".into(), "New preset 2".into()]);
}

#[test]
fn the_last_selected_preset_loads_at_start() {
    let (fake, settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::CreatePreset);
    engine.send(Command::RenamePreset {
        id: id(&engine.state(), "New preset"),
        name: "Gaming".into(),
    });
    engine.send(Command::SetGain(-4.0));
    engine.send(Command::SelectPreset(id(&engine.state(), &first)));
    engine.send(Command::SelectPreset(id(&engine.state(), "Gaming")));
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    let state = engine.state();
    assert_eq!(names(&state), [first, "Gaming".into()]);
    assert_eq!(in_use(&state), "Gaming");
    assert_eq!(state.gain_db, -4.0);
}

#[test]
fn the_preset_loads_at_start_with_no_microphone_chosen() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::default();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-4.0));
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert_eq!(in_use(&engine.state()), "New preset");
    assert_eq!(engine.state().gain_db, -4.0);
}

#[test]
fn each_microphone_remembers_its_preset() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-4.0));

    engine.send(Command::SelectInput("usb".into()));
    assert_eq!(in_use(&engine.state()), first);
    assert_eq!(engine.state().gain_db, 6.0);

    engine.send(Command::SelectInput("webcam".into()));
    assert_eq!(in_use(&engine.state()), "New preset");
    assert_eq!(engine.state().gain_db, -4.0);
}

#[test]
fn a_microphone_whose_preset_was_deleted_moves_to_the_first_preset() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-4.0));
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SelectPreset(id(&engine.state(), &first)));

    engine.send(Command::DeletePreset(id(&engine.state(), "New preset")));
    engine.send(Command::SelectInput("usb".into()));

    assert_eq!(in_use(&engine.state()), first);
    assert_eq!(engine.state().gain_db, 6.0);
}

#[test]
fn a_preset_goes_to_another_computer_through_a_file() {
    let (_fake, _settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    engine.send(Command::RenamePreset {
        id: id(&engine.state(), "New preset"),
        name: "Studio".into(),
    });
    engine.send(Command::SetGain(-4.0));
    engine.send(Command::SetCompressorOn(true));
    engine.send(Command::SetTone(30.0));
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("Studio.json");
    engine.send(Command::ExportPreset {
        id: id(&engine.state(), "Studio"),
        path: file.clone(),
    });
    assert_eq!(engine.state().preset_problem, None);
    let exported = engine.state();

    let (_other_fake, _other_settings, mut other) = setup();
    let first = in_use(&other.state());
    other.send(Command::ImportPreset(file));

    let state = other.state();
    assert_eq!(state.preset_problem, None);
    assert_eq!(names(&state), [first.clone(), "Studio".into()]);
    // Added, not put in use: the sound changes only when the user selects it.
    assert_eq!(in_use(&state), first);
    other.send(Command::SelectPreset(id(&state, "Studio")));
    let state = other.state();
    assert_eq!(
        (state.gain_db, state.compressor_on, state.tone, state.eq),
        (exported.gain_db, true, 30.0, exported.eq)
    );
}

#[test]
fn an_imported_preset_gets_a_name_of_its_own() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("preset.json");
    engine.send(Command::ExportPreset {
        id: engine.state().preset.unwrap(),
        path: file.clone(),
    });

    engine.send(Command::ImportPreset(file));

    assert_eq!(
        names(&engine.state()),
        [first.clone(), format!("{first} 2")]
    );
}

#[test]
fn a_file_that_is_not_a_preset_is_refused() {
    let (_fake, _settings, mut engine) = setup();
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("notes.json");
    fs::write(&file, r#"{ "gain_db": 6 }"#).unwrap();
    let before = engine.state().presets;

    engine.send(Command::ImportPreset(file));

    let state = engine.state();
    assert_eq!(state.presets, before);
    assert_eq!(
        state.preset_problem.as_deref(),
        Some("notes.json is not a Hushy preset")
    );

    // The next preset change clears it.
    engine.send(Command::NextPreset);
    assert_eq!(engine.state().preset_problem, None);
}

#[test]
fn a_missing_file_is_reported() {
    let (_fake, _settings, mut engine) = setup();
    let files = tempfile::tempdir().unwrap();

    engine.send(Command::ImportPreset(files.path().join("gone.json")));

    let problem = engine.state().preset_problem.unwrap();
    assert!(problem.starts_with("Could not open gone.json"), "{problem}");
}

#[test]
fn an_imported_preset_is_kept_in_range() {
    let (_fake, _settings, mut engine) = setup();
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("loud.json");
    fs::write(
        &file,
        r#"{ "hushy_preset": 1, "name": "Loud", "tuning": { "gain_db": 90, "room": -5 } }"#,
    )
    .unwrap();

    engine.send(Command::ImportPreset(file));
    engine.send(Command::SelectPreset(id(&engine.state(), "Loud")));

    let state = engine.state();
    assert_eq!((state.gain_db, state.room, state.noise), (24.0, 0.0, true));
}

#[test]
fn an_export_that_cannot_be_written_is_reported() {
    let (_fake, _settings, mut engine) = setup();
    let files = tempfile::tempdir().unwrap();
    // A folder where the file must go.
    let file = files.path().join("taken.json");
    fs::create_dir(&file).unwrap();

    engine.send(Command::ExportPreset {
        id: engine.state().preset.unwrap(),
        path: file,
    });

    let problem = engine.state().preset_problem.unwrap();
    assert!(
        problem.starts_with("Could not save taken.json"),
        "{problem}"
    );
}

const OLD_SETTINGS: &str = r#"{
    "input": { "id": "usb", "name": "USB Microphone" },
    "output": { "id": "cable", "name": "CABLE Input" },
    "noise": false,
    "gain_db": -2.0,
    "tone": 40.0
}"#;

#[test]
fn an_upgrade_keeps_the_sound_as_a_preset_of_its_own() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    fs::write(settings.path().join("settings.json"), OLD_SETTINGS).unwrap();

    let mut engine = Engine::new(fake.clone(), settings.path());

    let state = engine.state();
    assert_eq!(names(&state)[1], "My old setup");
    assert_eq!(in_use(&state), "My old setup");
    assert_eq!(
        (state.noise, state.gain_db, state.tone),
        (false, -2.0, 40.0)
    );
    // The first preset is there too.
    engine.send(Command::SelectPreset(state.presets[0].id.clone()));
    assert_eq!(engine.state().gain_db, 6.0);
    engine.send(Command::SelectPreset(id(&engine.state(), "My old setup")));
    drop(engine);

    let engine = Engine::new(fake, settings.path());
    let state = engine.state();
    assert_eq!(names(&state).len(), 2);
    assert_eq!(in_use(&state), "My old setup");
    assert_eq!(
        (state.noise, state.gain_db, state.tone),
        (false, -2.0, 40.0)
    );
}

#[test]
fn presets_made_again_keep_the_sound_of_every_microphone() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    fs::write(settings.path().join("settings.json"), OLD_SETTINGS).unwrap();
    // Settings for each microphone, then the presets file lost.
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SetGain(3.0));
    engine.send(Command::SelectInput("usb".into()));
    drop(engine);
    fs::remove_file(settings.path().join("presets.json")).unwrap();

    let mut engine = Engine::new(fake, settings.path());

    assert_eq!(in_use(&engine.state()), "My old setup");
    assert_eq!(engine.state().gain_db, -2.0);
    engine.send(Command::SelectInput("webcam".into()));
    assert_eq!(engine.state().gain_db, 3.0);
}

#[test]
fn a_damaged_presets_file_is_set_aside_and_the_sound_kept() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::SetGain(-4.0));
    drop(engine);
    let file = settings.path().join("presets.json");
    fs::write(&file, "{ not json").unwrap();

    let engine = Engine::new(fake, settings.path());

    let state = engine.state();
    assert_eq!(state.gain_db, -4.0);
    assert_eq!(in_use(&state), "My old setup");
    let kept = fs::read_dir(settings.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .any(|name| name.starts_with("presets.damaged"));
    assert!(kept, "the damaged file is kept for the user");
}

#[test]
fn presets_are_kept_through_an_interrupted_write() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    let file = settings.path().join("presets.json");
    let previous = fs::read(&file).unwrap();
    fs::create_dir(settings.path().join("presets.json.partial")).unwrap();

    engine.send(Command::CreatePreset);

    assert!(engine.state().warning.is_some());
    assert_eq!(fs::read(&file).unwrap(), previous);
    drop(engine);
    let engine = Engine::new(fake, settings.path());
    assert_eq!(engine.state().presets.len(), 2);
}

#[test]
fn microphones_that_share_a_preset_share_its_sound() {
    let (_fake, settings, mut engine) = setup();
    engine.send(Command::SetGain(-4.0));
    let shared = engine.state().preset.unwrap();
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SelectPreset(shared));
    engine.send(Command::SetGain(2.0));

    engine.send(Command::SelectInput("usb".into()));

    // What is heard is what the preset holds, so an export gives that sound.
    assert_eq!(engine.state().gain_db, 2.0);
    let file = settings.path().join("export.json");
    engine.send(Command::ExportPreset {
        id: engine.state().preset.unwrap(),
        path: file.clone(),
    });
    let (_other_fake, _other_settings, mut other) = setup();
    other.send(Command::ImportPreset(file));
    let imported = other.state().presets[1].id.clone();
    other.send(Command::SelectPreset(imported));
    assert_eq!(other.state().gain_db, 2.0);
}

#[test]
fn an_upgraded_microphone_with_another_sound_gets_a_preset_of_its_own() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    fs::write(settings.path().join("settings.json"), OLD_SETTINGS).unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(3.0));
    engine.send(Command::SelectInput("usb".into()));
    drop(engine);
    // As the version before presets left them.
    fs::remove_file(settings.path().join("presets.json")).unwrap();
    for entry in fs::read_dir(settings.path().join("mics")).unwrap() {
        let path = entry.unwrap().path();
        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        file.as_object_mut().unwrap().remove("preset");
        fs::write(&path, file.to_string()).unwrap();
    }
    let mut engine = Engine::new(fake, settings.path());

    engine.send(Command::SelectInput("webcam".into()));
    assert_eq!(in_use(&engine.state()), "Webcam");
    assert_eq!(engine.state().gain_db, 3.0);
    // Its changes stay out of the sound of the other microphone.
    engine.send(Command::SetGain(9.0));
    engine.send(Command::SelectInput("usb".into()));
    assert_eq!(in_use(&engine.state()), "My old setup");
    assert_eq!(engine.state().gain_db, -2.0);
}

#[test]
fn an_upgraded_microphone_with_the_sound_of_a_preset_takes_that_preset() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "webcam", "cable");
    engine.send(Command::SelectInput("usb".into()));
    drop(engine);
    fs::remove_file(settings.path().join("presets.json")).unwrap();
    for entry in fs::read_dir(settings.path().join("mics")).unwrap() {
        let path = entry.unwrap().path();
        let mut file: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        file.as_object_mut().unwrap().remove("preset");
        fs::write(&path, file.to_string()).unwrap();
    }
    let mut engine = Engine::new(fake, settings.path());
    let before = names(&engine.state());

    engine.send(Command::SelectInput("webcam".into()));

    assert_eq!(names(&engine.state()), before);
    // Only a preset no other microphone uses: here the first, not the
    // microphone in use's own.
    assert_eq!(in_use(&engine.state()), "Calls");
}

#[test]
fn a_presets_file_that_cannot_be_read_now_is_never_written_over() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    drop(engine);
    let file = settings.path().join("presets.json");
    let saved = fs::read(&file).unwrap();
    // Unreadable, as when another program holds it: a folder in its place.
    let kept = settings.path().join("kept.json");
    fs::rename(&file, &kept).unwrap();
    fs::create_dir(&file).unwrap();

    let mut engine = Engine::new(fake.clone(), settings.path());
    let problem = engine.state().preset_problem.expect("the problem is told");
    assert!(problem.starts_with("Could not read presets"), "{problem}");
    engine.send(Command::CreatePreset);
    engine.send(Command::SetGain(-8.0));
    assert!(engine.state().preset_problem.is_some());
    drop(engine);

    assert!(file.is_dir(), "nothing written in its place");
    fs::remove_dir(&file).unwrap();
    fs::rename(&kept, &file).unwrap();
    assert_eq!(fs::read(&file).unwrap(), saved);
    let engine = Engine::new(fake, settings.path());
    let state = engine.state();
    assert_eq!(names(&state), ["Calls", "New preset"]);
    assert_eq!(state.preset_problem, None);
    // The microphone follows the preset it had before.
    assert_eq!(in_use(&state), "New preset");
    assert_eq!(state.gain_db, 6.0);
}

#[test]
fn a_preset_from_a_newer_version_is_refused() {
    let (_fake, _settings, mut engine) = setup();
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("future.json");
    fs::write(
        &file,
        r#"{ "hushy_preset": 2, "name": "Future", "tuning": {} }"#,
    )
    .unwrap();

    engine.send(Command::ImportPreset(file));

    assert_eq!(engine.state().presets.len(), 1);
    assert_eq!(
        engine.state().preset_problem.as_deref(),
        Some("future.json was made by a newer version of Hushy")
    );
}

#[test]
fn a_new_microphone_gets_its_own_copy_of_the_preset_in_use() {
    let (_fake, _settings, mut engine) = setup();
    let first = in_use(&engine.state());
    engine.send(Command::SetGain(-4.0));

    engine.send(Command::SelectInput("webcam".into()));

    let state = engine.state();
    assert_eq!(names(&state), [first.clone(), "Webcam".into()]);
    assert_eq!(in_use(&state), "Webcam");
    assert_eq!(state.gain_db, -4.0);
    // Its changes leave the other microphone's sound alone.
    engine.send(Command::SetGain(3.0));
    engine.send(Command::SelectInput("usb".into()));
    assert_eq!(in_use(&engine.state()), first);
    assert_eq!(engine.state().gain_db, -4.0);
}

#[test]
fn the_copy_gets_a_name_of_its_own() {
    let (_fake, _settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    engine.send(Command::RenamePreset {
        id: id(&engine.state(), "New preset"),
        name: "Webcam".into(),
    });

    engine.send(Command::SelectInput("webcam".into()));

    assert_eq!(in_use(&engine.state()), "Webcam 2");
}

#[test]
fn the_first_microphone_takes_the_preset_in_use() {
    let (_fake, _settings, engine) = setup();

    assert_eq!(engine.state().presets.len(), 1);
}

#[test]
fn restarting_and_reconnecting_make_no_copies() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SelectInput("usb".into()));
    let before = names(&engine.state());
    drop(engine);

    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SelectInput("webcam".into()));
    fake.unplug("webcam");
    engine.send(Command::Watch);
    fake.plug_input("webcam", "Webcam");
    engine.send(Command::Watch);
    engine.send(Command::SelectInput("usb".into()));
    engine.send(Command::SelectInput("webcam".into()));

    assert_eq!(names(&engine.state()), before);
    assert_eq!(in_use(&engine.state()), "Webcam");
}

#[test]
fn while_presets_cannot_be_read_microphones_keep_their_preset() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::CreatePreset);
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SelectInput("usb".into()));
    drop(engine);
    let file = settings.path().join("presets.json");
    let kept = settings.path().join("kept.json");
    fs::rename(&file, &kept).unwrap();
    fs::create_dir(&file).unwrap();

    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetGain(-8.0));
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SetGain(-9.0));
    let first = engine.state().presets[0].id.clone();
    engine.send(Command::SelectPreset(first.clone()));
    engine.send(Command::DeletePreset(engine.state().presets[1].id.clone()));
    engine.send(Command::SelectInput("usb".into()));
    drop(engine);
    fs::remove_dir(&file).unwrap();
    fs::rename(&kept, &file).unwrap();

    let mut engine = Engine::new(fake, settings.path());
    assert_eq!(names(&engine.state()), ["Calls", "New preset", "Webcam"]);
    assert_eq!(in_use(&engine.state()), "New preset");
    engine.send(Command::SelectInput("webcam".into()));
    assert_eq!(in_use(&engine.state()), "Webcam");
}

#[test]
fn presets_made_again_never_link_two_microphones() {
    let settings = tempfile::tempdir().unwrap();
    let fake = FakeDevices::standard();
    fs::write(settings.path().join("settings.json"), OLD_SETTINGS).unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SelectInput("usb".into()));
    drop(engine);
    fs::remove_file(settings.path().join("presets.json")).unwrap();

    let mut engine = Engine::new(fake, settings.path());
    engine.send(Command::SelectInput("webcam".into()));
    engine.send(Command::SetGain(9.0));
    engine.send(Command::SelectInput("usb".into()));

    assert_eq!(engine.state().gain_db, -2.0);
}
