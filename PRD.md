# Hushy: Product Requirements Document

2026-12-17

## 1. Introduction

This document specifies Hushy, a desktop tool that controls and tunes a microphone on Windows and macOS. The tool processes the microphone signal and sends the result to other applications. It has a small, clear user interface. After version 1 is complete, the project becomes open source.

### 1.1 Current condition

- Equalizer APO applies noise cancellation to one USB microphone on a Windows 11 laptop.
- The chain has the RNNoise plugin, a 6 dB preamp and a 7 dB cut at 6 kHz.
- The user has no simple visual control to set noise cancellation to on or off.
- The user changes the settings in text files or in a different editor.
- The plugin file is in the Downloads folder. If a person moves or deletes it, noise cancellation stops.

### 1.2 Goals

- G1: Set noise cancellation to on or off with one action.
- G2: Tune any microphone with visual controls.
- G3: Keep a different set of settings for each microphone.
- G4: Use the same design and the same sound processing on Windows and macOS.
- G5: Use few computer resources.
- G6: Publish the source code, so that other persons can use and change the tool.

### 1.3 Non-goals

Version 1 does not include these functions:

- Control of speakers or headphones
- A mixer for more than one input
- Third-party plugin hosting
- Cloud accounts, data synchronization or telemetry
- A custom virtual audio driver
- Mobile or Linux versions

### 1.4 Definitions

| Term | Definition |
| --- | --- |
| Virtual cable | A software audio device that moves sound from one application to a different application |
| Processing chain | The series of audio processors that change the microphone signal |
| Preset | A saved set of processing settings |
| Voice pad | A square pad that sets the tone (left and right) and the room sound (up) with one point |
| Room | A short reverb that makes the voice sound as if it is in a room |
| Bypass | A state in which the tool sends the signal without changes |
| Latency | The delay between the input signal and the output signal |
| DSP | Digital signal processing |

## 2. Users and system overview

The primary user is the owner of the laptop. The user speaks in voice calls and games, and also records audio. After the open-source release, other persons with different microphones and computers can also use the tool.

### 2.1 Use cases

| ID | Use case | Result |
| --- | --- | --- |
| UC1 | Stop background noise during a call | The user sets noise cancellation to on with a hotkey. |
| UC2 | Stop all sound from the microphone | The user mutes the microphone with a hotkey. |
| UC3 | Make the voice clearer | The user moves the square on the voice pad, or changes the EQ and the dynamics settings. |
| UC4 | Compare the processed sound with the raw sound | The user records a clip and plays both versions. |
| UC5 | Change the settings for a different task | The user selects a preset. |

### 2.2 Architecture

The tool has two parts. The audio engine, written in Rust, captures and processes the sound. The user interface, built with Tauri, shows the controls and sends the settings to the engine.

The engine sends the processed signal to a virtual cable. On Windows, the installer installs the virtual cable and the tool makes it the default microphone. Target applications that use the default microphone need no change. In other target applications, and on macOS, the user selects the virtual cable as the microphone.

```mermaid
flowchart LR
    mic[Microphone] --> gain
    subgraph engine [Audio engine]
        direction LR
        gain[Input gain] --> nc[Noise cancel] --> eq[EQ] --> gate[Gate] --> comp[Compressor] --> room[Room] --> lim[Limiter]
    end
    lim --> cable[Virtual cable] --> apps[Discord, games, OBS]
```

| Component | Technology |
| --- | --- |
| Application shell | Tauri |
| User interface | Web technologies (HTML, CSS, TypeScript) |
| Audio input and output | Rust, with the `cpal` library |
| Noise cancellation | `nnnoiseless`, a Rust version of RNNoise |
| EQ, gate, compressor, room, limiter | Custom Rust DSP code |
| Virtual cable, Windows | VB-CABLE |
| Virtual cable, macOS | BlackHole |
| Settings storage | Local files in the user data folder |

## 3. Functional requirements

The user accepted the default hotkeys. The numeric ranges and other default values in this section are proposals.

### 3.1 Devices

- FR-01: The tool must show a list of all available microphones.
- FR-02: The user must be able to select the input microphone and the output device.
- FR-03: The tool must select the virtual cable as the default output, if it is installed.
- FR-04: If the virtual cable is not installed, the tool must show how to install it.
- FR-05: The tool must save separate settings for each microphone.
- FR-06: If the selected microphone disconnects, the tool must show a warning. It must not select a different microphone without approval.
- FR-07: When that microphone connects again, the tool must start the processing again.
- FR-08: On Windows, while the tool runs, the virtual cable microphone (CABLE Output) must be the default recording device and the default communications device.
- FR-09: When the user quits the tool, it must restore the previous default devices. It must save them, so that it can also restore them after a sudden stop and a new start.

### 3.2 Processing chain

The tool must process the signal in this sequence: input gain, noise cancellation, EQ (voice tone, then the five bands), gate, compressor, room, limiter.

- FR-10: The user must be able to set each processor to on or off.
- FR-11: The input gain range must be -24 dB to +24 dB.
- FR-12: Noise cancellation must use the RNNoise method at 48 kHz.
- FR-13: If the device uses a different sample rate, the engine must convert it.
- FR-14: The user must be able to adjust the noise cancellation strength from 0% to 100%.
- FR-15: The EQ must have a minimum of five bands.
- FR-16: Each EQ band must have a filter type, a frequency, a gain and a Q value.
- FR-17: The filter types must include peak, low shelf, high shelf, low-pass and high-pass.
- FR-18: The gate must have threshold, attack, hold and release controls.
- FR-19: The compressor must have threshold, ratio, attack, release and makeup gain controls.
- FR-20: The limiter must have a ceiling control. The default ceiling is -1 dBFS.
- FR-21: A setting change must apply while the audio runs, without clicks or dropouts.
- FR-22: The voice tone range must be -100 (warm) to +100 (bright). The default is 0, which changes nothing. Tone must not change the settings of the five bands.
- FR-23: The room range must be 0% to 100%. The default is 0%, which turns the reverb off. The reverb must not delay the direct sound.
- FR-24: The tool must have the spots Natural, Warm, Clear and Studio, which set tone and room. [docs/voice-pad.md](docs/voice-pad.md) gives their values.

### 3.3 Mute and bypass

- FR-25: Mute must send silence to the output.
- FR-26: Bypass must send the raw input signal to the output.
- FR-27: If the microphone is muted, bypass must not remove the mute.

### 3.4 Meters and test

- FR-30: The tool must show live level meters for the input and the output.
- FR-31: The meters must show a clip warning.
- FR-32: The tool must show the gain reduction of the compressor and the limiter.
- FR-33: The user must be able to record a test clip of a maximum of 30 seconds.
- FR-34: The user must be able to play the clip with processing or without processing.
- FR-35: The tool must keep the test clip in memory only. It deletes the clip when the application stops.

### 3.5 Presets

- FR-40: The user must be able to create, rename, duplicate, delete and select a preset.
- FR-41: The tool must ask for approval before it deletes a preset.
- FR-42: The first preset must copy the current sound: noise cancellation on, +6 dB gain, -7 dB at 6 kHz, Q 0.71.
- FR-43: The tool must load the last selected preset when it starts.
- FR-44: The user must be able to export and import presets as files.

### 3.6 Tray and hotkeys

- FR-50: A tray icon (Windows) or a menu bar icon (macOS) must show the current state: on, muted, bypass or error.
- FR-51: The icon menu must include noise cancellation, mute, bypass, presets, open window and quit.
- FR-52: When the user closes the window, the audio processing must continue.
- FR-53: The tool must have an option to start when the computer starts.
- FR-54: Global hotkeys must operate when a different application has the focus.
- FR-55: The user must be able to change each hotkey.
- FR-56: If a hotkey is not available, the tool must tell the user.

| Action | Windows default | macOS default |
| --- | --- | --- |
| Noise cancellation on or off | Ctrl+Alt+N | Control+Option+N |
| Mute on or off | Ctrl+Alt+M | Control+Option+M |
| Next preset | Ctrl+Alt+P | Control+Option+P |
| Bypass on or off | Ctrl+Alt+B | Control+Option+B |

## 4. User interface

The visual style is minimal. The main colors are black and white, with grays for surfaces, selection borders and secondary text. The dark theme is the default, and a light theme is also available. There is no accent color. White (dark theme) or black (light theme) shows active controls.

Components have no borders; a border shows only a selected state. The only typeface is Geist Sans, with tight letter spacing. Letter spacing becomes tighter as the text size increases. The design tokens are in the Penpot file for the project.

- UI-01: The main window must show the microphone selector, the preset selector and the meters at all times.
- UI-02: The noise cancellation switch and the mute button must be the most visible controls.
- UI-03: The voice panel must open with the voice pad. The user drags a square: right is brighter, left is warmer, up adds room. A mark shows the neutral position.
- UI-10: The voice panel must have a Fine tune view with the EQ curve. The user drags a point to change the frequency and the gain.
- UI-11: The voice pad must show its result in words and in values, and must show a Reset button and a Hold to compare button.
- UI-04: The user must be able to type an exact value for each control.
- UI-05: A double-click on a control must set its default value.
- UI-06: The user must be able to use all controls with a keyboard.
- UI-07: Color must not be the only indication of a state.
- UI-08: Text must have a contrast ratio of 4.5:1 or more.
- UI-09: The first start must guide the user to select a microphone. If the virtual cable is missing, it must also guide the user to set it up. It must tell the user to select CABLE Output in applications that do not use the default microphone.

## 5. Quality requirements

The user accepted the targets in this table. Measurements on the laptop and on the Mac must confirm them.

| ID | Property | Target |
| --- | --- | --- |
| NFR-01 | Added latency | 40 ms or less |
| NFR-02 | Processor load | Less than 5% of the total processor capacity |
| NFR-03 | Memory, window closed | Less than 150 MB |
| NFR-04 | Start time | Audio runs less than 3 seconds after the application starts |
| NFR-05 | Stability | No dropouts in a 4-hour test |
| NFR-06 | Privacy | The tool sends no audio and no data to a network |
| NFR-07 | Settings safety | A sudden stop of the application must not damage the settings file |

## 6. Platform requirements and constraints

- PR-01: The tool must operate on Windows 11.
- PR-02: The tool must operate on macOS 27 on Apple silicon. The test computer is a MacBook Air with an M2 processor and 16 GB of memory.
- PR-03: On macOS, the tool must ask for microphone permission.
- PR-04: The tool must not require administrator rights in normal operation.
- PR-05: The Windows installer includes the unchanged VB-CABLE package and installs it if it is missing and the user agrees. This step needs administrator rights. The installer and the tool must show that VB-CABLE is a VB-Audio product and donationware, with a link to vb-cable.com. They must tell the user if a restart is necessary. On macOS, the user installs BlackHole.
- PR-06: The user must turn off Equalizer APO for the microphone before normal use of the tool.
- PR-07: The application must continue to run. If it stops, the target applications receive no sound.

### 6.1 Open-source release

- OS-01: The repository must have a license file.
- OS-02: The repository must have a README file with installation and build instructions for Windows and macOS.
- OS-03: The repository must not contain personal data, local file paths or secret keys.
- OS-04: The licenses of all dependencies must agree with the project license.
- OS-05: The repository must not contain the VB-CABLE package. The build gets it from VB-Audio.

## 7. Delivery plan

The user must approve the software installations before the work starts. These are Rust, the Microsoft C++ build tools and VB-CABLE.

| Phase | Content | Exit condition |
| --- | --- | --- |
| 1 | Input, noise cancellation, virtual cable output, on/off switch | Discord receives clean sound. Latency is measured. |
| 2 | Gain, EQ, voice pad tone, meters | The user can tune the sound in the window. |
| 3 | Gate, compressor, room, limiter | All processors operate without dropouts. |
| 4 | Presets, test clip, tray, hotkeys, start with the computer, installer with VB-CABLE | All Windows acceptance tests pass. |
| 5 | macOS build and tests on the MacBook Air of the user | All macOS acceptance tests pass. |
| 6 | Open-source release | Requirements OS-01 through OS-04 are complete. |

## 8. Acceptance tests

- [ ] AT-01: Select each available microphone. The input meter moves when you speak.
- [ ] AT-02: Set noise cancellation to on with a fan in operation. The recorded clip has much less fan noise.
- [ ] AT-03: Push the mute hotkey during a game. The target application receives silence.
- [ ] AT-04: Change the EQ during a call. The sound changes without clicks.
- [ ] AT-05: Close the window. Audio processing continues.
- [ ] AT-06: Restart the computer. The last preset loads.
- [ ] AT-07: Disconnect the microphone, then connect it again. Processing starts again.
- [ ] AT-08: Run the tool for 4 hours. No dropouts occur.
- [ ] AT-09: Measure latency, processor load and memory. The values agree with section 5.
- [ ] AT-10: Do tests AT-01 through AT-09 on macOS.
- [ ] AT-11: Move the square from warm to bright while you speak. The recorded clip changes from darker to clearer, without clicks.
- [ ] AT-12: Set room to 0%. The clip has no added echo. Set it to 100%. The echo is audible and the words stay clear.

## 9. Risks

| Risk | Effect | Action |
| --- | --- | --- |
| Latency is too high | The user hears or causes a delay in calls | Measure it in phase 1. Use small audio buffers. |
| Input and output clocks drift | Clicks or dropouts occur after some time | Add a buffer with sample rate correction. |
| The application stops | Other applications receive no sound | Restart the engine after an error and show a warning. |
| Double processing with Equalizer APO | The voice sounds unnatural | Tell the user to turn off APO for the microphone. |
| Room sound makes speech hard to understand in calls | Listeners miss words. | The default is 0%. Limit the wet level and the decay. |
| Bluetooth hands-free microphone | Sound quality is low | Show a warning for this device type. |
| The tool stops suddenly while the virtual cable is the default microphone | Applications that use the default microphone receive no sound. | Restore the previous default devices at the next start (FR-09). |
| Windows has no documented interface to set the default device | A Windows update can stop FR-08. | Tell the user to select CABLE Output if the change fails. |
| Some organizations need a paid VB-CABLE license | Distribution to them breaks the license terms. | Read the VB-Audio license terms before the release. |
| macOS security controls | The application does not open on a different Mac | Sign and notarize the application before distribution. |

## 10. Decisions and open items

### 10.1 Closed items

| ID | Question | Decision |
| --- | --- | --- |
| OI-01 | What is the name of the tool? | Hushy |
| OI-02 | Which Mac is available for tests? | MacBook Air, M2, 16 GB, macOS 27 |
| OI-03 | Are the default hotkeys and the targets in section 5 acceptable? | Yes, for now |
| OI-04 | Will other persons receive the tool? | Yes. The project becomes open source. |
| OI-10 | How does the user shape the voice? | With the voice pad. The five-band curve stays as Fine tune. |
| OI-05 | Which license does the project use? | MIT. On macOS, BlackHole (GPL-3.0) is not installed by Hushy: Setup opens its download page. |
| OI-08 | Does the tool process the sound on the microphone device, without a virtual cable? | No. This needs a Windows audio processing object, which is fragile on devices of other vendors, and macOS has no known equivalent. The tool keeps the virtual cable and makes its setup automatic. |

### 10.2 Open items

| ID | Question |
| --- | --- |
| OI-06 | Will the project supply a signed macOS application? This needs a paid Apple developer account. |
| OI-07 | Must the tool operate on older macOS versions or on Intel Macs? |
| OI-09 | Can the macOS package include BlackHole and set it as the default microphone? |
