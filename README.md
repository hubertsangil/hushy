# Hushy

Hushy cleans up your microphone and sends the result to every app that listens: calls, streams and recordings. It removes background noise and lets you shape your voice, and it all happens on your computer.

- **Noise cancelling** with RNNoise, on by default, with a strength control.
- **Voice shaping:** gain, a voice pad for tone and room sound, a five-band equalizer, a gate, a compressor and a limiter.
- **Presets** for each microphone, which you can export and import.
- **Test clip:** record a few seconds and hear what apps hear.
- **Tray icon and hotkeys:** mute, bypass and noise cancelling work with the window closed.
- Windows 11, and macOS on Apple silicon.

Hushy is early software (version 0.1). Please report problems in [Issues](https://github.com/hubertsangil/hushy/issues).

## Install

Download the installer for your system from [Releases](https://github.com/hubertsangil/hushy/releases).

These builds are not signed with a paid certificate yet, so your system warns you the first time. Check the download first (see [Check a download](#check-a-download)), then:

**Windows** (`Hushy_<version>_x64-setup.exe`)

1. Run the installer. If SmartScreen says "Windows protected your PC", choose **More info**, then **Run anyway**.
2. The installer offers to install VB-CABLE, the virtual cable that carries your voice to other apps. It needs administrator rights. Restart the computer afterwards.

**macOS** (`Hushy_<version>_aarch64.dmg`)

1. Open the disk image and drag Hushy to Applications.
2. Open Hushy. If macOS says it cannot verify the app, open **System Settings, Privacy & Security**, scroll down to the message about Hushy, and choose **Open Anyway**.
3. Allow the microphone when macOS asks.
4. Setup sends you to [existential.audio/blackhole](https://existential.audio/blackhole/). Install **BlackHole 2ch** from there, then come back to Hushy.

Then, in each app that should hear Hushy, choose **CABLE Output** (Windows) or **BlackHole 2ch** (macOS) as the microphone. Hushy shows this on its last Setup step.

### Check a download

Each release lists a `SHA256SUMS.txt`. Compare it with your file:

```powershell
Get-FileHash .\Hushy_0.1.0_x64-setup.exe -Algorithm SHA256
```

```sh
shasum -a 256 Hushy_0.1.0_aarch64.dmg
```

Releases built by GitHub Actions also carry a build attestation. With the [GitHub CLI](https://cli.github.com/): `gh attestation verify <file> --repo hubertsangil/hushy`.

## Privacy

- Your voice is processed on your computer. Hushy sends no audio and no other data to any server, has no accounts, and collects no statistics.
- The test clip stays in memory and is deleted when Hushy quits.
- Hushy saves your settings and presets as small JSON files in its settings folder: `%APPDATA%\io.github.hubertsangil.hushy` on Windows, `~/Library/Application Support/io.github.hubertsangil.hushy` on macOS. They include the names of your audio devices.
- Hushy goes online only when you click a link in it: the virtual cable's download page, or this project's page.
- If you turn on "Start when the computer starts", Hushy adds itself to your sign-in items. Turning it off, or uninstalling, removes it.

## The virtual cable

Apps cannot listen to Hushy directly, so Hushy sends its output to a virtual audio cable that other apps use as a microphone.

- **Windows:** [VB-CABLE](https://vb-audio.com/Cable/) by VB-Audio. The installer includes the unchanged package and installs it if you agree. VB-CABLE is donationware: all participations are welcome at [www.vb-cable.com](https://www.vb-cable.com). Using it in a company or other organisation may need a paid license: see [VB-Audio's licensing page](https://vb-audio.com/Services/licensing.htm).
- **macOS:** [BlackHole](https://github.com/ExistentialAudio/BlackHole) by Existential Audio, GPL-3.0. Hushy does not include or install it. You install it yourself.

Hushy is not made, endorsed or supported by VB-Audio or Existential Audio.

## Build it yourself

You need [Node.js](https://nodejs.org/) 22 or newer and a stable [Rust](https://rustup.rs/) toolchain. On Windows, also the Microsoft C++ Build Tools. On macOS, the Xcode command line tools.

```sh
npm ci
npm run tauri dev
```

Run the tests with `cargo test --workspace`. `npm run build` checks contrast and types and builds the page.

Installers (details in [docs/installers.md](docs/installers.md)):

```powershell
./scripts/fetch-vbcable.ps1
npm run tauri build -- --bundles nsis
```

```sh
npm run tauri build -- --bundles dmg
```

`scripts/fetch-vbcable.ps1` downloads VB-CABLE from VB-Audio, checks its hash and signature, and puts it where the Windows installer takes it from. It is not part of this repository.

## License

Hushy is free software under the [MIT license](LICENSE). It comes with no warranty: see the license text. The software it includes, and the licenses it is used under, are in [THIRD_PARTY.md](THIRD_PARTY.md) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

To report a security problem, see [SECURITY.md](SECURITY.md).
