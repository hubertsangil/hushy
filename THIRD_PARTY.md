# Third-party software

## Included in Hushy

- **nnnoiseless** (Rust port of RNNoise), BSD-3-Clause. https://github.com/jneem/nnnoiseless
- **RNNoise**, by Jean-Marc Valin and Xiph.Org, BSD-3-Clause. https://github.com/xiph/rnnoise

Each of these needs its copyright notice kept wherever Hushy is distributed. Other Rust and npm dependencies carry their own licenses, which `cargo` and `npm` list.

## Not included: installed on request

- **BlackHole 2ch** (macOS), by Existential Audio, GPL-3.0. https://github.com/ExistentialAudio/BlackHole
  Hushy does not ship BlackHole. When the user clicks Install BlackHole in Setup, Hushy downloads the official signed package from existential.audio, checks its pinned SHA-256 and its Developer ID signature, and runs Apple's installer. See `src-tauri/src/blackhole.rs`.
- **VB-CABLE** (Windows), by VB-Audio, donationware. https://vb-audio.com/Cable/
  The Windows installer offers it unchanged from `src-tauri/vbcable`, which `scripts/fetch-vbcable.ps1` fills. Some organisations need a paid license: https://vb-audio.com/Services/licensing.htm
