//! The limiter: the last stage that changes the level, so nothing sent goes over
//! its ceiling.

mod support;

use hushy_engine::{Band, Command, Engine, FilterType};
use support::*;

/// Samples in a millisecond.
const MS: usize = RATE as usize / 1000;

/// An engine passing `usb` to `speakers`, nothing but the limiter at work.
fn setup() -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "speakers");
    engine.send(Command::SetNoise(false));
    (fake, settings, engine)
}

fn limiting() -> (FakeDevices, tempfile::TempDir, Engine) {
    let (fake, settings, mut engine) = setup();
    engine.send(Command::SetLimiterOn(true));
    (fake, settings, engine)
}

fn play(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("speakers", 1), signal)
}

fn steady(level: f32) -> Vec<f32> {
    vec![level; BLOCK * 50]
}

fn linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A second of speech-like sound: a tone that swells and falls, with sudden
/// peaks, reaching `peak`.
fn voice(peak: f32) -> Vec<f32> {
    (0..RATE as usize)
        .map(|n| {
            let t = n as f32 / RATE as f32;
            let swell = 0.5 + 0.5 * (t * 7.0).sin().abs();
            let tone = (t * 2.0 * std::f32::consts::PI * 220.0).sin() * 0.7
                + (t * 2.0 * std::f32::consts::PI * 1730.0).sin() * 0.3;
            let click = if n % 4801 == 0 { 1.0 } else { 0.0 };
            peak * (swell * tone * 0.8 + click * 0.2)
        })
        .collect()
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m: f32, s| m.max(s.abs()))
}

#[test]
fn the_limiter_starts_off_with_a_ceiling_of_minus_1_dbfs() {
    let (fake, _settings, engine) = setup();
    let state = engine.state();

    assert!(!state.limiter_on);
    assert_eq!(
        (state.limiter.ceiling_db, state.limiter.release_ms),
        (-1.0, 50.0)
    );
    assert_eq!(*play(&fake, &steady(0.95)).last().unwrap(), 0.95);
}

#[test]
fn the_output_never_exceeds_the_ceiling() {
    for ceiling in [-1.0, -6.0, -12.0, 0.0] {
        let (fake, _settings, mut engine) = limiting();
        engine.send(Command::SetLimiterCeiling(ceiling));
        // Everything that can raise the level, as far as it goes.
        engine.send(Command::SetGain(24.0));
        engine.send(Command::SetBand {
            index: 2,
            band: Band {
                kind: FilterType::Peak,
                frequency: 1730.0,
                gain_db: 12.0,
                q: 1.0,
            },
        });
        engine.send(Command::SetTone(100.0));
        engine.send(Command::SetRoom(100.0));
        engine.send(Command::SetCompressorOn(true));
        engine.send(Command::SetCompressorMakeup(24.0));

        let heard = play(&fake, &voice(1.0));

        let most = loudest(&heard);
        assert!(most <= linear(ceiling), "{ceiling} dB: {most}");
        // It limits, not silences.
        assert!(most > linear(ceiling) * 0.9, "{ceiling} dB: {most}");
    }
}

#[test]
fn the_ceiling_holds_while_playback_runs_at_another_pace() {
    let (fake, _settings, mut engine) = limiting();
    engine.send(Command::SetGain(24.0));
    let ceiling = linear(-1.0);

    // Playback takes less than arrives, so that the speed is corrected and
    // samples fall between those that were limited.
    let mut signal = voice(1.0);
    signal.extend(voice(1.0));
    let mut heard = Vec::new();
    for block in signal.chunks(BLOCK) {
        fake.speak("usb", block, 1);
        heard.extend(fake.hear("speakers", BLOCK - 10, 1));
    }

    assert!(loudest(&heard) <= ceiling, "{}", loudest(&heard));
}

#[test]
fn the_limiter_turns_down_rather_than_cuts_off() {
    let (fake, _settings, mut engine) = limiting();
    engine.send(Command::SetGain(24.0));
    let ceiling = linear(-1.0);
    let tone: Vec<f32> = (0..RATE as usize)
        .map(|n| (n as f32 / RATE as f32 * 2.0 * std::f32::consts::PI * 220.0).sin())
        .collect();

    let heard = play(&fake, &tone);

    // Cut off, most of a tone 24 dB too loud would sit at the ceiling.
    let settled = &heard[heard.len() / 2..];
    let at_ceiling = settled
        .iter()
        .filter(|s| s.abs() >= ceiling * 0.999)
        .count();
    assert!(
        at_ceiling < settled.len() / 5,
        "{at_ceiling} of {}",
        settled.len()
    );
}

#[test]
fn the_limiter_comes_after_room() {
    let (fake, _settings, mut engine) = limiting();
    engine.send(Command::SetRoom(100.0));
    play(&fake, &steady(linear(-1.5)));
    engine.meters();

    // Just under the ceiling: only the echo room adds can take it over.
    let heard = play(&fake, &steady(linear(-1.5)));

    assert!(engine.meters().limited_db > 0.1);
    assert!(loudest(&heard) <= linear(-1.0));
}

#[test]
fn sound_under_the_ceiling_is_left_alone() {
    let (fake, _settings, _engine) = limiting();
    let signal: Vec<f32> = voice(0.8);

    let heard = play(&fake, &signal);

    let (delay, audio) = after_silence(&heard);
    assert_eq!(audio, &signal[..signal.len() - delay]);
}

#[test]
fn the_limiter_lets_go_over_the_release_time() {
    for release in [5, 200] {
        let (fake, _settings, mut engine) = limiting();
        engine.send(Command::SetLimiterCeiling(-6.0));
        engine.send(Command::SetLimiterRelease(release as f32));
        play(&fake, &steady(1.0));

        // 6 dB of reduction falls away on a level just under the ceiling.
        let under = linear(-6.5);
        let mut signal = steady(under);
        signal.extend(steady(under));
        signal.extend(steady(under));
        let heard = play(&fake, &signal);

        let start = heard.iter().position(|&s| s < linear(-6.1)).unwrap();
        let from = 20.0 * heard[start].log10();
        let mark = from + (-6.5 - from) * (1.0 - (-1f32).exp());
        let taken = heard[start..]
            .iter()
            .position(|&s| 20.0 * s.log10() >= mark)
            .unwrap();
        assert!(taken.abs_diff(release * MS) <= MS, "{release} ms: {taken}");
        let last = *heard.last().unwrap();
        assert!((last - under).abs() < under * 0.001, "{last}");
    }
}

#[test]
fn switching_the_limiter_off_does_not_click() {
    let (fake, _settings, mut engine) = limiting();
    play(&fake, &steady(1.0));
    let mut heard = play(&fake, &steady(1.0));

    engine.send(Command::SetLimiterOn(false));
    heard.extend(play(&fake, &steady(1.0)));

    let step = heard
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(step < 0.001, "stepped by {step}");
    assert_eq!(*heard.last().unwrap(), 1.0);
}

#[test]
fn bypass_leaves_the_limiter_out() {
    let (fake, _settings, mut engine) = limiting();
    engine.send(Command::SetBypass(true));

    assert_eq!(*play(&fake, &steady(0.95)).last().unwrap(), 0.95);
}

#[test]
fn mute_stays_silent_with_the_limiter_on() {
    let (fake, _settings, mut engine) = limiting();
    engine.send(Command::SetMute(true));
    play(&fake, &steady(1.0));

    assert!(play(&fake, &steady(1.0)).iter().all(|&s| s == 0.0));
}

#[test]
fn the_reduction_is_metered() {
    let (fake, _settings, mut engine) = limiting();
    engine.send(Command::SetLimiterCeiling(-6.0));
    play(&fake, &steady(1.0));
    engine.meters();

    play(&fake, &steady(1.0));
    let meters = engine.meters();

    assert!(
        (meters.limited_db - 6.0).abs() < 0.01,
        "{}",
        meters.limited_db
    );
    assert!(
        (meters.output.db + 6.0).abs() < 0.01,
        "{}",
        meters.output.db
    );
    assert!(!meters.output.clipped);

    play(&fake, &steady(0.1));
    engine.meters();
    play(&fake, &steady(0.1));
    assert!(engine.meters().limited_db < 0.01);
}

#[test]
fn limiter_values_out_of_range_are_brought_into_it() {
    let (_fake, _settings, mut engine) = setup();
    let values = |engine: &Engine| {
        let l = engine.state().limiter;
        (l.ceiling_db, l.release_ms)
    };

    engine.send(Command::SetLimiterCeiling(6.0));
    engine.send(Command::SetLimiterRelease(5000.0));
    assert_eq!(values(&engine), (0.0, 1000.0));

    engine.send(Command::SetLimiterCeiling(-100.0));
    engine.send(Command::SetLimiterRelease(0.0));
    assert_eq!(values(&engine), (-24.0, 1.0));
}

#[test]
fn the_limiter_is_remembered_after_a_restart() {
    let (fake, settings, mut engine) = limiting();
    engine.send(Command::SetLimiterCeiling(-3.0));
    engine.send(Command::SetLimiterRelease(120.0));
    let tuned = engine.state().limiter;
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert!(engine.state().limiter_on);
    assert_eq!(engine.state().limiter, tuned);
}

#[test]
fn settings_from_before_the_compressor_and_limiter_still_load() {
    let (fake, settings) = (FakeDevices::standard(), tempfile::tempdir().unwrap());
    let old = r#"{
        "input": { "id": "usb", "name": "USB Microphone" },
        "output": { "id": "speakers", "name": "Speakers" },
        "noise": false,
        "gain_db": 6.0,
        "gate_on": true,
        "gate": { "threshold_db": -30.0, "attack_ms": 3.0, "hold_ms": 120.0, "release_ms": 150.0 }
    }"#;
    std::fs::write(settings.path().join("settings.json"), old).unwrap();

    let engine = Engine::new(fake, settings.path());
    let state = engine.state();

    assert_eq!(state.input.unwrap().id, "usb");
    assert_eq!(
        (state.gain_db, state.gate_on, state.gate.threshold_db),
        (6.0, true, -30.0)
    );
    assert!(!state.compressor_on && !state.limiter_on);
    assert_eq!(state.compressor, Default::default());
    assert_eq!(state.limiter, Default::default());
}
