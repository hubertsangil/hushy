//! The compressor: evens out the level, after the gate and before room.

mod support;

use hushy_engine::{Command, Engine};
use support::*;

/// -6 dBFS, 12 dB over the compressor's starting threshold of -18.
const LOUD: f32 = 0.5;
/// -30 dBFS, under it.
const QUIET: f32 = 0.031_622_78;
/// Samples in a millisecond.
const MS: usize = RATE as usize / 1000;

/// An engine passing `usb` to `speakers`, nothing but the compressor at work.
fn setup() -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine.send(Command::SetNoise(false));
    (fake, settings, engine)
}

/// An engine with the compressor on and no makeup gain, so that what comes out
/// shows the reduction alone.
fn compressing() -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::SetCompressorOn(true));
    engine.send(Command::SetCompressorMakeup(0.0));
    (fake, settings, engine)
}

fn play(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("speakers", 1), signal)
}

/// Half a second of a steady level: enough for the compressor to settle.
fn steady(level: f32) -> Vec<f32> {
    vec![level; BLOCK * 50]
}

/// What comes out once a steady level has been going for a while, in dBFS:
/// long enough for the longest release to have let go.
fn settled_db(fake: &FakeDevices, level: f32) -> f32 {
    play(fake, &steady(level));
    let heard = play(fake, &steady(level));
    20.0 * heard.last().unwrap().abs().log10()
}

#[track_caller]
fn assert_db(read: f32, expected: f32) {
    assert!(
        (read - expected).abs() < 0.05,
        "read {read} dB, expected {expected} dB"
    );
}

#[test]
fn the_compressor_starts_off_with_the_designs_values() {
    let (fake, _settings, engine) = setup();
    let state = engine.state();

    assert!(!state.compressor_on);
    let c = state.compressor;
    assert_eq!(
        (
            c.threshold_db,
            c.ratio,
            c.attack_ms,
            c.release_ms,
            c.makeup_db
        ),
        (-18.0, 3.0, 10.0, 120.0, 3.0)
    );
    assert_eq!(*play(&fake, &steady(LOUD)).last().unwrap(), LOUD);
}

#[test]
fn sound_over_the_threshold_is_reduced_by_the_ratio() {
    let (fake, _settings, mut engine) = compressing();

    // 12 dB over at 3:1 comes out 4 dB over.
    assert_db(settled_db(&fake, LOUD), -14.0);
    assert_db(settled_db(&fake, -LOUD), -14.0);

    engine.send(Command::SetCompressorRatio(4.0));
    assert_db(settled_db(&fake, LOUD), -15.0);

    engine.send(Command::SetCompressorThreshold(-12.0));
    assert_db(settled_db(&fake, LOUD), -10.5);
}

#[test]
fn sound_under_the_threshold_is_left_alone() {
    let (fake, _settings, _engine) = compressing();

    assert_eq!(*play(&fake, &steady(QUIET)).last().unwrap(), QUIET);
}

#[test]
fn makeup_gain_raises_everything() {
    let (fake, _settings, mut engine) = compressing();
    engine.send(Command::SetCompressorMakeup(6.0));

    assert_db(settled_db(&fake, LOUD), -8.0);
    assert_db(settled_db(&fake, QUIET), -24.0);
}

/// dBFS of a sample.
fn db(sample: f32) -> f32 {
    20.0 * sample.abs().log10()
}

/// Samples from `start` until `heard` has made 63% of the move from `from` to
/// `to` dB: one time constant.
fn time_constant(heard: &[f32], start: usize, from: f32, to: f32) -> usize {
    let mark = from + (to - from) * (1.0 - (-1f32).exp());
    heard[start..]
        .iter()
        .position(|&s| {
            if to < from {
                db(s) <= mark
            } else {
                db(s) >= mark
            }
        })
        .unwrap()
}

#[test]
fn the_compressor_closes_in_over_the_attack_time() {
    for attack in [1, 50] {
        let (fake, _settings, mut engine) = compressing();
        engine.send(Command::SetCompressorAttack(attack as f32));
        // Just under the threshold, then 12 dB over it.
        play(&fake, &steady(0.12));

        let heard = play(&fake, &steady(LOUD));

        let start = heard.iter().position(|&s| s > 0.2).unwrap();
        let taken = time_constant(&heard, start, -6.0, -14.0);
        assert!(taken.abs_diff(attack * MS) <= MS, "{attack} ms: {taken}");
    }
}

#[test]
fn the_compressor_lets_go_over_the_release_time() {
    for release in [50, 400] {
        let (fake, _settings, mut engine) = compressing();
        engine.send(Command::SetCompressorRelease(release as f32));
        play(&fake, &steady(LOUD));
        play(&fake, &steady(LOUD));

        // 3 dB under the threshold: the 8 dB of reduction falls away, from -29 to -21 dB.
        let quiet = 10f32.powf(-21.0 / 20.0);
        let mut signal = steady(quiet);
        signal.extend(steady(quiet));
        let heard = play(&fake, &signal);

        let start = heard.iter().position(|&s| s < 0.1).unwrap();
        let taken = time_constant(&heard, start, -29.0, -21.0);
        assert!(taken.abs_diff(release * MS) <= MS, "{release} ms: {taken}");
    }
}

#[test]
fn switching_the_compressor_does_not_click() {
    let (fake, _settings, mut engine) = setup();
    let mut heard = play(&fake, &steady(LOUD));

    engine.send(Command::SetCompressorOn(true));
    heard.extend(play(&fake, &steady(LOUD)));
    engine.send(Command::SetCompressorOn(false));
    heard.extend(play(&fake, &steady(LOUD)));

    let (_, audio) = after_silence(&heard);
    let step = audio
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(step < 0.01, "stepped by {step}");
    // 8 dB down and 3 dB made up.
    assert!(audio.iter().any(|&s| s < LOUD * 0.6));
    assert_eq!(*audio.last().unwrap(), LOUD);
}

#[test]
fn bypass_leaves_the_compressor_out() {
    let (fake, _settings, mut engine) = setup();
    engine.send(Command::SetCompressorOn(true));
    engine.send(Command::SetBypass(true));

    assert_eq!(*play(&fake, &steady(LOUD)).last().unwrap(), LOUD);
}

#[test]
fn the_compressor_works_after_the_gate() {
    let (fake, _settings, mut engine) = setup();
    // Makeup gain would lift quiet sound over the gate, if the gate came after it.
    engine.send(Command::SetGateOn(true));
    engine.send(Command::SetGateThreshold(-40.0));
    engine.send(Command::SetCompressorOn(true));
    engine.send(Command::SetCompressorMakeup(24.0));

    // -50 dBFS: under the gate's threshold, so silenced before makeup gain.
    assert_eq!(*play(&fake, &steady(0.003_162)).last().unwrap(), 0.0);
}

#[test]
fn the_reduction_is_metered() {
    let (fake, _settings, engine) = compressing();
    play(&fake, &steady(LOUD));
    engine.meters();

    play(&fake, &steady(LOUD));
    let reduced = engine.meters().compressed_db;
    assert!((reduced - 8.0).abs() < 0.05, "{reduced}");

    play(&fake, &steady(QUIET));
    play(&fake, &steady(QUIET));
    engine.meters();
    play(&fake, &steady(QUIET));
    assert!(engine.meters().compressed_db < 0.01);
}

#[test]
fn compressor_values_out_of_range_are_brought_into_it() {
    let (_fake, _settings, mut engine) = setup();
    let values = |engine: &Engine| {
        let c = engine.state().compressor;
        (
            c.threshold_db,
            c.ratio,
            c.attack_ms,
            c.release_ms,
            c.makeup_db,
        )
    };

    engine.send(Command::SetCompressorThreshold(20.0));
    engine.send(Command::SetCompressorRatio(500.0));
    engine.send(Command::SetCompressorAttack(5000.0));
    engine.send(Command::SetCompressorRelease(5000.0));
    engine.send(Command::SetCompressorMakeup(100.0));
    assert_eq!(values(&engine), (0.0, 20.0, 100.0, 1000.0, 24.0));

    engine.send(Command::SetCompressorThreshold(-200.0));
    engine.send(Command::SetCompressorRatio(0.0));
    engine.send(Command::SetCompressorAttack(-1.0));
    engine.send(Command::SetCompressorRelease(-1.0));
    engine.send(Command::SetCompressorMakeup(-10.0));
    assert_eq!(values(&engine), (-60.0, 1.0, 0.1, 10.0, 0.0));
}

#[test]
fn the_compressor_is_remembered_after_a_restart() {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::SetCompressorOn(true));
    engine.send(Command::SetCompressorThreshold(-24.0));
    engine.send(Command::SetCompressorRatio(6.0));
    let tuned = engine.state().compressor;
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert!(engine.state().compressor_on);
    assert_eq!(engine.state().compressor, tuned);
}
