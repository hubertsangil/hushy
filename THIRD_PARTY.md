# Third-party software

Hushy is MIT-licensed (see `LICENSE`). It uses the software below.

## Included in Hushy

The full license text and copyright notice of every package that goes into the app, Rust and npm, is in [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md). The installers carry that file, and Settings, About opens it. Two of them matter most:

- **nnnoiseless** (Rust port of RNNoise), BSD-3-Clause. https://github.com/jneem/nnnoiseless
- **RNNoise**, by Jean-Marc Valin and Xiph.Org, BSD-3-Clause. https://github.com/xiph/rnnoise
- **Geist** (the typeface, from `@fontsource-variable/geist`), SIL Open Font License 1.1. https://github.com/vercel/geist-font

`THIRD_PARTY_LICENSES.md` is generated: `npm run licenses` rebuilds it, and the checks job fails when the file in the repository is out of date.

## Made for Hushy

- The sounds in `ui/public/sounds` are rendered by `scripts/sounds/thock.mjs`, from synthesis alone. They are not recordings, and no sample or third-party sound is in them. Sounds from Openverse and other libraries are used as listening references on the developer's computer only, and never go into the repository.
- The logo, icons, installer art and animation (`brand/`, `src-tauri/icons`, `ui/splash`) are made for Hushy.
- The test voice in `engine/tests/fixtures` is made by `scripts/make-test-voice.py`. It is not a recording of a person.

## Not included: the user installs them

- **BlackHole 2ch** (macOS), by Existential Audio, GPL-3.0. https://github.com/ExistentialAudio/BlackHole
  Hushy does not ship BlackHole and does not install it. Setup opens https://existential.audio/blackhole/ and the user installs it from there. Its license asks apps that are not GPL-3.0 to get permission before they distribute or install it.
- **VB-CABLE** (Windows), by VB-Audio, donationware. https://vb-audio.com/Cable/
  The Windows installer offers the unchanged package, as VB-Audio's licensing page allows ("distribution of the VB-CABLE package AS IS together with your application"): the installer and the app say that it is VB-Audio's donationware, with a link to www.vb-cable.com. The package is not in this repository: `scripts/fetch-vbcable.ps1` downloads it, and checks its hash and signature, when the installer is built. Some organisations need a paid license: https://vb-audio.com/Services/licensing.htm
  "VB-CABLE" and "VB-Audio" belong to VB-Audio Software. BlackHole belongs to Existential Audio. Hushy is not made or endorsed by either.

## Tools used to make Hushy

The `.claude` folder, which holds the author's local agent settings and skills, is not in the repository. `skills-lock.json` names the agent skills that Hushy did not write (`earshot`, `real-sound`, MIT, by Leon Lin). Nothing from them ends up in the app.
