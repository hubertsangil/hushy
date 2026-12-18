//! The test clip: up to 30 seconds of the microphone, recorded raw and as apps
//! hear it, played on the speakers or headphones and never on the cable. It is
//! kept in memory only.

mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use hushy_engine::{ClipState, Command, Engine, Status};
use support::*;

/// What +6 dB of gain multiplies the voice by.
const GAIN: f32 = 1.995_262_3;

/// An engine sending `usb` to the cable, with only +6 dB of gain on, so the
/// processed sound is the raw sound twice as loud.
fn recording_engine(fake: &FakeDevices, settings: &tempfile::TempDir) -> Engine {
    let mut engine = Engine::new(fake.clone(), settings.path());
    engine.send(Command::SetNoise(false));
    engine.send(Command::SetGain(6.0));
    select(&mut engine, "usb", "cable");
    assert_eq!(engine.state().status, Status::Running);
    engine
}

/// Speaks into the microphone while apps listen on the cable; returns what they heard.
fn speak(fake: &FakeDevices, signal: &[f32]) -> Vec<f32> {
    run(fake, ("usb", 1), ("cable", 1), signal)
}

/// A voice quiet enough that gain does not take it past full scale.
fn voice(samples: usize) -> Vec<f32> {
    ramp(samples).iter().map(|s| s * 0.25).collect()
}

/// What a mono output plays over `frames`.
fn listen(fake: &FakeDevices, id: &str, frames: usize) -> Vec<f32> {
    let mut heard = Vec::new();
    while heard.len() < frames {
        heard.extend(fake.hear(id, BLOCK.min(frames - heard.len()), 1));
    }
    heard
}

fn record(engine: &mut Engine, fake: &FakeDevices, signal: &[f32]) {
    engine.send(Command::RecordClip);
    speak(fake, signal);
    engine.send(Command::StopClip);
}

fn clip(engine: &Engine) -> ClipState {
    engine.state().clip.expect("a clip")
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
}

#[test]
fn a_recorded_clip_plays_on_the_speakers_with_processing() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let signal = voice(BLOCK * 20);
    record(&mut engine, &fake, &signal);

    engine.send(Command::PlayClip);
    let heard = listen(&fake, "speakers", signal.len());

    assert!(engine.state().clip_processed);
    let processed: Vec<f32> = signal.iter().map(|s| s * GAIN).collect();
    assert!(close(&heard, &processed));
}

#[test]
fn a_recorded_clip_plays_on_the_speakers_without_processing() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let signal = voice(BLOCK * 20);
    record(&mut engine, &fake, &signal);

    engine.send(Command::SetClipProcessed(false));
    engine.send(Command::PlayClip);
    let heard = listen(&fake, "speakers", signal.len());

    assert!(!engine.state().clip_processed);
    assert_eq!(heard, signal);
}

#[test]
fn the_clip_plays_on_every_channel_of_the_speakers() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let signal = voice(BLOCK * 4);
    record(&mut engine, &fake, &signal);
    engine.send(Command::SetClipProcessed(false));

    engine.send(Command::PlayClip);
    let heard = fake.hear("speakers", BLOCK, 2);

    let left: Vec<f32> = heard.iter().step_by(2).copied().collect();
    let right: Vec<f32> = heard.iter().skip(1).step_by(2).copied().collect();
    assert_eq!(left, signal[..BLOCK]);
    assert_eq!(right, signal[..BLOCK]);
}

#[test]
fn the_state_tells_how_long_the_clip_is_and_where_it_plays() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    assert_eq!(engine.state().clip, None);

    engine.send(Command::RecordClip);
    speak(&fake, &voice(RATE as usize));
    let recording = clip(&engine);
    assert!(recording.recording && !recording.playing);
    assert!((recording.seconds - 1.0).abs() < 1e-3);
    engine.send(Command::StopClip);
    assert!(!clip(&engine).recording);

    engine.send(Command::PlayClip);
    listen(&fake, "speakers", RATE as usize / 4);
    let playing = clip(&engine);
    assert!(playing.playing);
    assert!((playing.position - 0.25).abs() < 1e-3);
}

#[test]
fn recording_stops_by_itself_after_30_seconds() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);

    engine.send(Command::RecordClip);
    speak(&fake, &vec![0.1; RATE as usize * 31]);

    let clip = clip(&engine);
    assert!(!clip.recording);
    assert_eq!(clip.seconds, 30.0);
}

#[test]
fn the_clip_stops_at_its_end() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let signal = voice(BLOCK * 4);
    record(&mut engine, &fake, &signal);

    engine.send(Command::PlayClip);
    let heard = listen(&fake, "speakers", signal.len() + BLOCK * 2);
    engine.send(Command::Watch);

    assert!(heard[signal.len()..].iter().all(|&s| s == 0.0));
    assert!(!clip(&engine).playing);
    // The speakers are let go.
    assert!(!fake.is_open("speakers"));
}

#[test]
fn stop_ends_the_playback() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 20));
    engine.send(Command::PlayClip);
    listen(&fake, "speakers", BLOCK);

    engine.send(Command::StopClip);

    assert!(!clip(&engine).playing);
    assert!(listen(&fake, "speakers", BLOCK).iter().all(|&s| s == 0.0));
}

#[test]
fn playing_again_starts_from_the_beginning() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let signal = voice(BLOCK * 20);
    record(&mut engine, &fake, &signal);
    engine.send(Command::SetClipProcessed(false));
    engine.send(Command::PlayClip);
    listen(&fake, "speakers", BLOCK * 5);

    engine.send(Command::PlayClip);

    assert_eq!(listen(&fake, "speakers", BLOCK), signal[..BLOCK]);
}

#[test]
fn switching_between_raw_and_processed_keeps_the_place() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let signal = voice(BLOCK * 20);
    record(&mut engine, &fake, &signal);
    engine.send(Command::PlayClip);
    listen(&fake, "speakers", BLOCK * 5);

    engine.send(Command::SetClipProcessed(false));
    let heard = listen(&fake, "speakers", BLOCK * 5);

    // A short fade, then the raw sound from where the processed one was.
    assert!(!engine.state().clip_processed);
    assert_eq!(heard[BLOCK..], signal[BLOCK * 6..BLOCK * 10]);
    let worst = heard
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(worst < 0.01, "jumped by {worst}");
}

#[test]
fn the_clip_never_plays_on_the_cable_and_apps_keep_hearing_the_microphone() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    fake.plug_input("cable-mic", "CABLE Output");
    fake.set_defaults("usb", "usb");
    let mut engine = recording_engine(&fake, &settings);
    let defaults = fake.defaults();
    let clip_signal = voice(BLOCK * 20);
    record(&mut engine, &fake, &clip_signal);

    engine.send(Command::PlayClip);
    let live = vec![-0.2; BLOCK * 10];
    let mut cable = Vec::new();
    let mut speakers = Vec::new();
    for block in live.chunks(BLOCK) {
        fake.speak("usb", block, 1);
        cable.extend(fake.hear("cable", BLOCK, 1));
        speakers.extend(fake.hear("speakers", BLOCK, 1));
    }

    let processed: Vec<f32> = clip_signal.iter().map(|s| s * GAIN).collect();
    assert!(close(&speakers, &processed[..speakers.len()]));
    // The cable carries the live voice only, without a break, once what was
    // still on its way from the recording is out.
    assert!(
        cable[BLOCK * 2..]
            .iter()
            .all(|&s| (s - -0.2 * GAIN).abs() < 1e-5)
    );
    let state = engine.state();
    assert_eq!(state.output.unwrap().id, "cable");
    assert_eq!(state.status, Status::Running);
    assert_eq!(fake.defaults(), defaults);
}

#[test]
fn the_clip_plays_on_the_default_output() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    fake.plug_output("headphones", "Headphones");
    fake.set_default_output("headphones");
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 4));

    engine.send(Command::PlayClip);

    assert!(fake.is_open("headphones"));
    assert!(!fake.is_open("speakers"));
    assert!(listen(&fake, "headphones", BLOCK).iter().any(|&s| s != 0.0));
}

#[test]
fn when_the_cable_is_the_default_output_the_clip_plays_on_another_output() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    fake.set_default_output("cable");
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 4));

    engine.send(Command::PlayClip);

    assert!(fake.is_open("speakers"));
    assert!(listen(&fake, "speakers", BLOCK).iter().any(|&s| s != 0.0));
    assert!(clip(&engine).playing);
}

#[test]
fn with_no_output_but_the_cable_the_clip_says_why_it_cannot_play() {
    let fake = FakeDevices::default();
    fake.plug_input("usb", "USB Microphone");
    fake.plug_output("cable", "CABLE Input");
    fake.set_default_output("cable");
    let settings = flat_settings();
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 4));

    engine.send(Command::PlayClip);

    let state = engine.state();
    assert!(!state.clip.unwrap().playing);
    assert_eq!(
        state.clip_problem.as_deref(),
        Some("No speakers or headphones found")
    );
}

#[test]
fn the_clip_plays_at_the_rate_it_was_recorded() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    fake.set_rate("usb", 44_100);
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(441 * 4));

    engine.send(Command::PlayClip);

    assert_eq!(fake.playback_rate("speakers"), Some(44_100));
}

#[test]
fn deleting_the_clip_removes_it_at_once() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 20));
    engine.send(Command::PlayClip);
    listen(&fake, "speakers", BLOCK);

    engine.send(Command::DeleteClip);

    assert_eq!(engine.state().clip, None);
    assert!(!fake.is_open("speakers"));
    engine.send(Command::PlayClip);
    assert!(!fake.is_open("speakers"));
    assert_eq!(engine.state().clip, None);
}

#[test]
fn deleting_while_recording_throws_the_recording_away() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    engine.send(Command::RecordClip);
    speak(&fake, &voice(BLOCK * 4));

    engine.send(Command::DeleteClip);
    speak(&fake, &voice(BLOCK * 4));

    assert_eq!(engine.state().clip, None);
}

#[test]
fn recording_again_replaces_the_clip() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 20));

    let second = vec![0.1; BLOCK * 3];
    record(&mut engine, &fake, &second);
    engine.send(Command::SetClipProcessed(false));
    engine.send(Command::PlayClip);

    assert!((clip(&engine).seconds - 0.03).abs() < 1e-4);
    assert_eq!(listen(&fake, "speakers", second.len()), second);
}

#[test]
fn stopping_before_any_sound_leaves_no_clip() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);

    engine.send(Command::RecordClip);
    engine.send(Command::StopClip);

    assert_eq!(engine.state().clip, None);
}

#[test]
fn playing_while_recording_ends_the_recording_first() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    engine.send(Command::RecordClip);
    speak(&fake, &voice(BLOCK * 4));

    engine.send(Command::PlayClip);
    speak(&fake, &voice(BLOCK * 4));

    let clip = clip(&engine);
    assert!(!clip.recording && clip.playing);
    assert!((clip.seconds - 0.04).abs() < 1e-4);
}

#[test]
fn the_clip_is_kept_in_memory_only() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let files = |dir: &std::path::Path| {
        let mut sizes: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|f| f.unwrap())
            .map(|f| (f.file_name(), f.metadata().unwrap().len()))
            .collect();
        sizes.sort();
        sizes
    };
    let before = files(settings.path());

    record(&mut engine, &fake, &voice(RATE as usize * 2));
    engine.send(Command::PlayClip);

    assert_eq!(files(settings.path()), before);
    drop(engine);
    let restarted = recording_engine(&fake, &settings);
    assert_eq!(restarted.state().clip, None);
}

#[test]
fn quitting_deletes_the_clip() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 20));
    engine.send(Command::PlayClip);

    engine.quit();

    assert_eq!(engine.state().clip, None);
    assert!(!fake.is_open("speakers"));
}

#[test]
fn recording_needs_a_running_microphone() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = Engine::new(fake.clone(), settings.path());

    engine.send(Command::RecordClip);

    let state = engine.state();
    assert_eq!(state.clip, None);
    assert_eq!(
        state.clip_problem.as_deref(),
        Some("Choose a microphone to record")
    );
}

#[test]
fn muting_silences_apps_but_not_the_clip() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    engine.send(Command::SetMute(true));
    let signal = voice(BLOCK * 20);

    engine.send(Command::RecordClip);
    let apps = speak(&fake, &signal);
    engine.send(Command::StopClip);
    engine.send(Command::PlayClip);
    let heard = listen(&fake, "speakers", signal.len());

    assert!(apps.iter().all(|&s| s == 0.0));
    let processed: Vec<f32> = signal.iter().map(|s| s * GAIN).collect();
    assert!(close(&heard, &processed));
}

#[test]
fn with_bypass_on_the_processed_clip_is_what_apps_hear() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    engine.send(Command::SetBypass(true));
    // Long enough for the gain to ease back to none.
    speak(&fake, &voice(BLOCK * 5));
    let signal = voice(BLOCK * 20);
    record(&mut engine, &fake, &signal);

    engine.send(Command::PlayClip);

    assert!(listen(&fake, "speakers", signal.len()) == signal);
}

#[test]
fn unplugging_the_microphone_ends_the_recording_and_keeps_what_was_recorded() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    engine.send(Command::RecordClip);
    speak(&fake, &voice(BLOCK * 10));

    fake.unplug("usb");
    engine.send(Command::Watch);
    fake.plug_input("usb", "USB Microphone");
    engine.send(Command::Watch);
    speak(&fake, &voice(BLOCK * 10));

    let clip = clip(&engine);
    assert!(!clip.recording);
    assert!((clip.seconds - 0.1).abs() < 1e-4);
}

#[test]
fn unplugging_the_speakers_stops_the_clip_and_says_so() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 20));
    engine.send(Command::PlayClip);

    fake.unplug("speakers");
    engine.send(Command::Watch);

    let state = engine.state();
    assert!(!state.clip.unwrap().playing);
    assert_eq!(
        state.clip_problem.as_deref(),
        Some("Speakers is not connected")
    );
    assert_eq!(state.status, Status::Running);
}

#[test]
fn a_broken_output_stream_stops_the_clip() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    record(&mut engine, &fake, &voice(BLOCK * 20));
    engine.send(Command::PlayClip);

    fake.fail_stream("speakers");
    engine.send(Command::Watch);

    assert!(!clip(&engine).playing);
    assert!(!fake.is_open("speakers"));
    assert!(engine.state().clip_problem.is_some());
}

#[test]
fn the_waveform_follows_the_loudness_of_the_clip() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let mut signal = vec![0.0; RATE as usize];
    signal.extend(vec![0.25; RATE as usize]);
    record(&mut engine, &fake, &signal);

    let processed = clip(&engine).peaks;
    engine.send(Command::SetClipProcessed(false));
    let raw = clip(&engine).peaks;

    let half = raw.len() / 2;
    assert!(raw.len() >= 50);
    assert!(raw[..half - 1].iter().all(|&p| p == 0.0));
    assert!(raw[half + 1..].iter().all(|&p| (p - 0.25).abs() < 1e-6));
    assert!(
        processed[half + 1..]
            .iter()
            .all(|&p| (p - 0.25 * GAIN).abs() < 1e-5)
    );
}

// Counts allocations made by the test's own thread while counting is on, to
// check the audio callbacks.

struct Counting;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

fn note() {
    if COUNTING.try_with(Cell::get).unwrap_or(false) {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        note();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        note();
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs `audio` as the audio thread would; returns how often it allocated or freed.
fn allocations(audio: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    COUNTING.with(|c| c.set(true));
    audio();
    COUNTING.with(|c| c.set(false));
    ALLOCATIONS.load(Ordering::Relaxed) - before
}

#[test]
fn recording_and_playing_allocate_nothing_on_the_audio_thread() {
    let (fake, settings) = (FakeDevices::standard(), flat_settings());
    let mut engine = recording_engine(&fake, &settings);
    let signal = voice(BLOCK * 3100);
    let mut buffer = vec![0.0; BLOCK];
    // Gets the live audio going before counting.
    speak(&fake, &signal[..BLOCK * 10]);

    engine.send(Command::RecordClip);
    // Past the 30 s limit, so that the end of the recording is counted too.
    let recording = allocations(|| {
        for block in signal.chunks(BLOCK) {
            fake.speak("usb", block, 1);
            fake.hear_into("cable", &mut buffer, 1);
        }
    });
    engine.send(Command::PlayClip);
    let playing = allocations(|| {
        for _ in 0..200 {
            fake.hear_into("speakers", &mut buffer, 1);
        }
    });
    engine.send(Command::SetClipProcessed(false));
    engine.send(Command::DeleteClip);
    // A recording the audio thread still holds, deleted and replaced.
    engine.send(Command::RecordClip);
    fake.speak("usb", &signal[..BLOCK], 1);
    engine.send(Command::DeleteClip);
    engine.send(Command::RecordClip);
    let deleting = allocations(|| fake.speak("usb", &signal[..BLOCK], 1));

    assert_eq!((recording, playing, deleting), (0, 0, 0));
}
