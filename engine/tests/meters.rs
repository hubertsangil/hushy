mod support;

use hushy_engine::{Command, Engine};
use support::*;

/// What a meter reads when nothing at all arrives.
const FLOOR: f32 = -120.0;

/// An engine passing the USB microphone to the cable, with noise cancellation off
/// so that levels stay as they were fed in.
fn engine(fake: &FakeDevices) -> (Engine, tempfile::TempDir) {
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(fake.clone(), settings.path());
    select(&mut engine, "usb", "cable");
    engine.send(Command::SetNoise(false));
    (engine, settings)
}

/// A square wave, so that every sample sits at the peak.
fn tone(amplitude: f32) -> Vec<f32> {
    (0..BLOCK * 10)
        .map(|n| if n % 48 < 24 { amplitude } else { -amplitude })
        .collect()
}

#[track_caller]
fn assert_db(read: f32, expected: f32) {
    assert!(
        (read - expected).abs() < 0.1,
        "read {read} dB, expected {expected} dB"
    );
}

#[test]
fn both_meters_read_the_peak_of_the_signal_in_dbfs() {
    let fake = FakeDevices::standard();
    let (engine, _settings) = engine(&fake);

    run(&fake, ("usb", 1), ("cable", 1), &tone(0.5));

    let meters = engine.meters();
    assert_db(meters.input.db, -6.02);
    assert_db(meters.output.db, -6.02);
    assert!(!meters.input.clipped && !meters.output.clipped);
}

#[test]
fn a_reading_covers_only_the_time_since_the_one_before() {
    let fake = FakeDevices::standard();
    let (engine, _settings) = engine(&fake);
    run(&fake, ("usb", 1), ("cable", 1), &tone(1.0));
    run(&fake, ("usb", 1), ("cable", 1), &vec![0.0; BLOCK * 10]);
    engine.meters();

    run(&fake, ("usb", 1), ("cable", 1), &tone(0.1));

    let meters = engine.meters();
    assert_db(meters.input.db, -20.0);
    assert_db(meters.output.db, -20.0);
    assert!(!meters.input.clipped && !meters.output.clipped);
}

#[test]
fn full_scale_is_reported_as_clipping() {
    let fake = FakeDevices::standard();
    let (engine, _settings) = engine(&fake);

    run(&fake, ("usb", 1), ("cable", 1), &tone(1.0));

    let meters = engine.meters();
    assert!(meters.input.clipped && meters.output.clipped);
    assert_db(meters.input.db, 0.0);
}

#[test]
fn one_clipping_channel_is_enough_to_warn() {
    let fake = FakeDevices::standard();
    let (engine, _settings) = engine(&fake);
    // Averaged to mono, the left channel's full scale would read as half.
    let left_only: Vec<f32> = tone(1.0).iter().flat_map(|&s| [s, 0.0]).collect();

    run(&fake, ("usb", 2), ("cable", 1), &left_only);

    let meters = engine.meters();
    assert!(meters.input.clipped);
    assert_db(meters.input.db, 0.0);
    assert_db(meters.output.db, -6.02);
}

#[test]
fn the_output_meter_shows_what_noise_cancellation_removed() {
    let fake = FakeDevices::standard();
    let (mut engine, _settings) = engine(&fake);
    engine.send(Command::SetNoise(true));
    // A steady hum, which noise cancellation takes out once it has heard a second of it.
    let hum: Vec<f32> = (0..RATE as usize)
        .map(|n| 0.1 * (n as f32 * 2.0 * std::f32::consts::PI * 50.0 / RATE as f32).sin())
        .collect();
    run(&fake, ("usb", 1), ("cable", 1), &hum);
    engine.meters();

    run(&fake, ("usb", 1), ("cable", 1), &hum);

    let meters = engine.meters();
    assert_db(meters.input.db, -20.0);
    assert!(
        meters.output.db < -30.0,
        "output reads {} dB",
        meters.output.db
    );
}

#[test]
fn silence_reads_as_the_floor() {
    let fake = FakeDevices::standard();
    let (engine, _settings) = engine(&fake);

    run(&fake, ("usb", 1), ("cable", 1), &vec![0.0; BLOCK * 10]);

    let meters = engine.meters();
    assert_eq!(meters.input.db, FLOOR);
    assert_eq!(meters.output.db, FLOOR);
}

#[test]
fn levels_from_before_a_device_change_are_forgotten() {
    let fake = FakeDevices::standard();
    let (mut engine, _settings) = engine(&fake);
    run(&fake, ("usb", 1), ("cable", 1), &tone(1.0));

    engine.send(Command::SelectInput("webcam".into()));

    let meters = engine.meters();
    assert_eq!(meters.input.db, FLOOR);
    assert_eq!(meters.output.db, FLOOR);
    assert!(!meters.input.clipped && !meters.output.clipped);
}
