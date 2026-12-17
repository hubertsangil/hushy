mod support;

use hushy_engine::{Command, Engine};
use support::*;

/// 1.5 s of a synthetic voice saying "Hello, can you hear me", 48 kHz mono.
fn voice() -> Vec<f32> {
    let wav = include_bytes!("fixtures/voice.wav");
    wav[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| i16::from_le_bytes(b) as f32 / 32_768.0)
        .collect()
}

/// Steady low rumble, like a fan, the same on every run: random noise through a
/// low-pass filter.
fn fan(samples: usize) -> Vec<f32> {
    let mut seed: u32 = 1;
    let mut rumble = 0.0;
    (0..samples)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let white = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            rumble += 0.05 * (white - rumble);
            rumble * 0.2
        })
        .collect()
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// The shift of `heard` against `said`, up to 50 ms, that lines up their first
/// half second best, in samples.
fn delay(said: &[f32], heard: &[f32]) -> usize {
    let said = &said[..RATE as usize / 2];
    let score = |lag: usize| -> f32 { said.iter().zip(&heard[lag..]).map(|(a, b)| a * b).sum() };
    (0..RATE as usize / 20)
        .max_by(|&a, &b| score(a).total_cmp(&score(b)))
        .unwrap()
}

fn engine(fake: &FakeDevices) -> (Engine, tempfile::TempDir) {
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    (engine, settings)
}

#[test]
fn noise_cancellation_is_on_from_the_first_start() {
    let settings = tempfile::tempdir().unwrap();

    let engine = Engine::new(FakeDevices::standard(), settings.path());

    assert!(engine.state().noise);
}

#[test]
fn fan_noise_is_removed() {
    let fake = FakeDevices::standard();
    let (_engine, _settings) = engine(&fake);

    let noise = fan(RATE as usize * 2);
    let heard = run(&fake, ("usb", 1), ("cable", 1), &noise);

    let last_second = &heard[RATE as usize..];
    let reduction = rms(last_second) / rms(&noise);
    assert!(
        reduction < 0.1,
        "fan noise kept at {:.0}%",
        reduction * 100.0
    );
}

#[test]
fn the_voice_comes_through_noise_cancellation() {
    let fake = FakeDevices::standard();
    let (_engine, _settings) = engine(&fake);
    let said = voice();

    let heard = run(&fake, ("usb", 1), ("cable", 1), &said);

    let kept = rms(&heard) / rms(&said);
    assert!(kept > 0.5, "voice kept at {:.0}%", kept * 100.0);
}

#[test]
fn noise_cancellation_adds_little_delay() {
    let fake = FakeDevices::standard();
    let (_engine, _settings) = engine(&fake);
    let said = voice();

    let heard = run(&fake, ("usb", 1), ("cable", 1), &said);

    // Includes the 10 ms cushion every output keeps, but not the devices' own buffers.
    let ms = delay(&said, &heard) as f32 * 1000.0 / RATE as f32;
    println!("delay through the engine with noise cancellation: {ms:.1} ms");
    assert!(ms <= 30.0, "added {ms:.1} ms");
}

#[test]
fn a_44_1_khz_microphone_is_converted_for_noise_cancellation() {
    let fake = FakeDevices::standard();
    fake.set_rate("usb", 44_100);
    let (_engine, _settings) = engine(&fake);

    let noise = fan(44_100 * 2);
    let heard = run(&fake, ("usb", 1), ("cable", 1), &noise);

    assert_eq!(fake.playback_rate("cable"), Some(44_100));
    let last_second = &heard[44_100..];
    assert!(last_second.len() >= 44_000, "the output fell behind");
    let reduction = rms(last_second) / rms(&noise);
    assert!(
        reduction < 0.1,
        "fan noise kept at {:.0}%",
        reduction * 100.0
    );
}

#[test]
fn turning_noise_cancellation_off_passes_the_microphone_unchanged() {
    let fake = FakeDevices::standard();
    let (mut engine, _settings) = engine(&fake);
    run(&fake, ("usb", 1), ("cable", 1), &fan(BLOCK * 10));

    engine.send(Command::SetNoise(false));

    assert!(!engine.state().noise);
    // Let what was cleaned before the switch play out.
    run(&fake, ("usb", 1), ("cable", 1), &vec![0.0; BLOCK * 10]);
    let signal = ramp(BLOCK * 10);
    let heard = run(&fake, ("usb", 1), ("cable", 1), &signal);
    let start = heard
        .iter()
        .position(|&s| s == signal[0])
        .expect("the ramp never arrived");
    assert_eq!(&heard[start..], &signal[..heard.len() - start]);
}

#[test]
fn the_noise_switch_is_remembered_after_a_restart() {
    let fake = FakeDevices::standard();
    let (mut engine, settings) = engine(&fake);
    engine.send(Command::SetNoise(false));
    drop(engine);

    let engine = Engine::new(fake, settings.path());

    assert!(!engine.state().noise);
}
