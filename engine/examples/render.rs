//! Cleans a WAV file with the same RNNoise that the app uses, for the website demo.
//!
//!     cargo run -p hushy-engine --example render -- noisy.wav clean.wav
//!
//! The input is mono 16-bit PCM at 48 kHz, which is what RNNoise needs.

use std::{env, fs};

use nnnoiseless::DenoiseState;

const FRAME: usize = DenoiseState::FRAME_SIZE;
const RATE: u32 = 48_000;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage: render <input.wav> <output.wav>");
        std::process::exit(2);
    };
    let bytes = fs::read(input).expect("cannot read the input file");
    let samples = read_pcm16_mono_48k(&bytes);

    let mut denoise = DenoiseState::new();
    let mut cleaned = Vec::with_capacity(samples.len());
    let mut out = [0.0f32; FRAME];
    for (n, block) in samples.chunks(FRAME).enumerate() {
        let mut frame = [0.0f32; FRAME];
        frame[..block.len()].copy_from_slice(block);
        denoise.process_frame(&mut out, &frame);
        // The first frame of RNNoise is a fade in from nothing: skip it, as the app does.
        if n > 0 {
            cleaned.extend_from_slice(&out[..block.len()]);
        }
    }
    cleaned.extend(std::iter::repeat(0.0).take(samples.len() - cleaned.len()));
    fs::write(output, write_pcm16_mono_48k(&cleaned)).expect("cannot write the output file");
}

/// Finds the `data` chunk and returns its samples on the 16-bit scale, as RNNoise expects.
fn read_pcm16_mono_48k(bytes: &[u8]) -> Vec<f32> {
    assert!(&bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE", "not a WAV file");
    let mut at = 12;
    let mut format_ok = false;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
        if id == b"fmt " {
            let channels = u16::from_le_bytes(body[2..4].try_into().unwrap());
            let rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            let bits = u16::from_le_bytes(body[14..16].try_into().unwrap());
            format_ok = channels == 1 && rate == RATE && bits == 16;
        } else if id == b"data" {
            assert!(format_ok, "the input must be mono, 16-bit, 48 kHz");
            return body
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32)
                .collect();
        }
        at += 8 + size + (size & 1);
    }
    panic!("no data chunk");
}

fn write_pcm16_mono_48k(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&(s.round().clamp(-32768.0, 32767.0) as i16).to_le_bytes());
    }
    out
}
