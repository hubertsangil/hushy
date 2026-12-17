//! The gate: silence between sentences, after the equalizer.

mod support;

use hushy_engine::{Command, Engine};
use support::*;

/// -20 dBFS, well above the gate's starting threshold of -45.
const LOUD: f32 = 0.1;
/// -60 dBFS, well below it.
const QUIET: f32 = 0.001;
/// Samples in a millisecond.
const MS: usize = RATE as usize / 1000;

/// An engine passing `usb` to `speakers`, nothing but the gate at work.
fn setup() -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine.send(Command::SetNoise(false));
    (fake, settings, engine)
}

/// What the speakers play while the microphone delivers `signal`.
fn play(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("speakers", 1), signal)
}

/// Half a second of a steady level: enough for the gate to settle.
fn steady(level: f32) -> Vec<f32> {
    vec![level; BLOCK * 50]
}

/// What comes out once a steady level has been going for a while.
fn settled(fake: &FakeDevices, level: f32) -> f32 {
    *play(fake, &steady(level)).last().unwrap()
}

#[test]
fn the_gate_starts_off_with_the_designs_values() {
    let (fake, _settings, engine) = setup();
    let state = engine.state();

    assert!(!state.gate_on);
    let gate = state.gate;
    assert_eq!(
        (
            gate.threshold_db,
            gate.attack_ms,
            gate.hold_ms,
            gate.release_ms
        ),
        (-45.0, 3.0, 120.0, 150.0)
    );
    assert_eq!(settled(&fake, QUIET), QUIET);
}

#[test]
fn sound_under_the_threshold_is_silenced_and_louder_sound_passes() {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetGateOn(true));

    assert_eq!(settled(&fake, QUIET), 0.0);
    assert_eq!(settled(&fake, LOUD), LOUD);
    assert_eq!(settled(&fake, -LOUD), -LOUD);
    assert_eq!(settled(&fake, QUIET), 0.0);
}

#[test]
fn the_threshold_decides_what_counts_as_quiet() {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetGateOn(true));

    engine.send(Command::SetGateThreshold(-70.0));
    assert_eq!(settled(&fake, QUIET), QUIET);

    engine.send(Command::SetGateThreshold(-10.0));
    assert_eq!(settled(&fake, LOUD), 0.0);
}

/// Loud, then quiet: what comes out of the quiet part.
fn after_speech(hold_ms: f32, release_ms: f32) -> Vec<f32> {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetGateOn(true));
    engine.send(Command::SetGateHold(hold_ms));
    engine.send(Command::SetGateRelease(release_ms));
    let mut signal = steady(LOUD);
    signal.extend(steady(QUIET));
    signal.extend(steady(QUIET));
    let heard = play(&fake, &signal);
    let last_loud = heard.iter().rposition(|&s| s == LOUD).unwrap();
    heard[last_loud + 1..].to_vec()
}

/// How many samples pass before `heard` first satisfies `is`.
fn until(heard: &[f32], is: impl Fn(f32) -> bool) -> usize {
    heard.iter().position(|&s| is(s)).unwrap()
}

#[test]
fn the_gate_stays_open_for_the_hold_time() {
    let short = until(&after_speech(0.0, 100.0), |s| s == 0.0);
    let long = until(&after_speech(200.0, 100.0), |s| s == 0.0);

    assert!((long - short).abs_diff(200 * MS) <= MS, "{short} to {long}");
}

#[test]
fn the_gate_closes_over_the_release_time() {
    for release in [50, 400] {
        let heard = after_speech(100.0, release as f32);

        // Fading from where it begins to where nothing is left.
        let fading = until(&heard, |s| s == 0.0) - until(&heard, |s| s < QUIET);

        assert!(
            fading.abs_diff(release * MS) <= MS,
            "{release} ms: {fading}"
        );
    }
}

#[test]
fn the_gate_opens_over_the_attack_time() {
    for attack in [1, 50] {
        let (fake, _settings, mut engine) = setup();
        engine.send(Command::SetGateOn(true));
        engine.send(Command::SetGateAttack(attack as f32));
        play(&fake, &steady(0.0));

        let heard = play(&fake, &steady(LOUD));

        let rising = until(&heard, |s| s == LOUD) - until(&heard, |s| s > 0.0);
        assert!(rising.abs_diff(attack * MS) <= MS, "{attack} ms: {rising}");
    }
}

#[test]
fn switching_the_gate_does_not_click() {
    let (fake, _settings, mut engine) = setup();
    let mut heard = play(&fake, &vec![0.004; BLOCK * 50]);

    engine.send(Command::SetGateOn(true));
    heard.extend(play(&fake, &vec![0.004; BLOCK * 50]));
    engine.send(Command::SetGateOn(false));
    heard.extend(play(&fake, &vec![0.004; BLOCK * 50]));

    let (_, audio) = after_silence(&heard);
    let step = audio
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(step < 0.0001, "stepped by {step}");
    assert_eq!(*audio.last().unwrap(), 0.004);
    assert!(audio.contains(&0.0));
}

#[test]
fn bypass_leaves_the_gate_out() {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetGateOn(true));
    engine.send(Command::SetBypass(true));

    assert_eq!(settled(&fake, QUIET), QUIET);
}

#[test]
fn the_gate_listens_after_the_equalizer() {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetGateOn(true));
    // -48 dBFS is under the threshold; +12 dB of low shelf lifts it over.
    let under = 0.004;
    assert_eq!(settled(&fake, under), 0.0);

    let mut shelf = engine.state().eq[0];
    shelf.gain_db = 12.0;
    engine.send(Command::SetBand {
        index: 0,
        band: shelf,
    });

    assert!(settled(&fake, under) > under * 3.0);
}

#[test]
fn the_level_the_gate_hears_is_metered() {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetGain(6.0));
    engine.send(Command::SetGateOn(true));
    play(&fake, &steady(QUIET));
    engine.meters();

    play(&fake, &steady(QUIET));

    let meters = engine.meters();
    // -54 dB into the gate, and nothing out of it.
    assert!((meters.gate.db + 54.0).abs() < 0.1, "{}", meters.gate.db);
    assert_eq!(meters.output.db, -120.0);
}

#[test]
fn gate_values_out_of_range_are_brought_into_it() {
    let (_fake, _settings, mut engine) = setup();
    let gate = |engine: &Engine| {
        let gate = engine.state().gate;
        (
            gate.threshold_db,
            gate.attack_ms,
            gate.hold_ms,
            gate.release_ms,
        )
    };

    engine.send(Command::SetGateThreshold(20.0));
    engine.send(Command::SetGateAttack(5000.0));
    engine.send(Command::SetGateHold(5000.0));
    engine.send(Command::SetGateRelease(5000.0));
    assert_eq!(gate(&engine), (0.0, 100.0, 1000.0, 1000.0));

    engine.send(Command::SetGateThreshold(-200.0));
    engine.send(Command::SetGateAttack(-1.0));
    engine.send(Command::SetGateHold(-1.0));
    engine.send(Command::SetGateRelease(-1.0));
    assert_eq!(gate(&engine), (-80.0, 0.1, 0.0, 10.0));
}

#[test]
fn the_gate_is_remembered_after_a_restart() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::SetGateOn(true));
    engine.send(Command::SetGateThreshold(-30.0));
    engine.send(Command::SetGateHold(250.0));
    let tuned = engine.state().gate;
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert!(engine.state().gate_on);
    assert_eq!(engine.state().gate, tuned);
}
