# Installers

| | File | Built with |
| --- | --- | --- |
| Windows | `Hushy_<version>_x64-setup.exe` (NSIS, installs for the current user, offers VB-CABLE) | `npm run tauri build -- --bundles nsis` on Windows, after `scripts/fetch-vbcable.ps1` |
| macOS | `Hushy_<version>_aarch64.dmg` | `npm run tauri build -- --bundles dmg` on a Mac; a DMG cannot be built on Windows |

Output goes to `target/release/bundle/`. The `Installers` workflow (`.github/workflows/installers.yml`) builds both: run it from the Actions tab, or push a tag like `v0.1.0` to also draft a GitHub release.

## Config

- `src-tauri/tauri.windows.conf.json`: NSIS options, header and sidebar images, `windows/hooks.nsh` (VB-CABLE step, cleanup on uninstall).
- `src-tauri/tauri.macos.conf.json`: DMG window (660 × 400, app and Applications icon positions), entitlements.
- `src-tauri/Info.plist`: the microphone permission text macOS shows (`NSMicrophoneUsageDescription`).
- `src-tauri/macos/entitlements.plist`: `audio-input`, which the hardened runtime needs to reach the microphone.

## Art

`python brand/installer.py` redraws `src-tauri/windows/header.bmp`, `sidebar.bmp` and `src-tauri/macos/dmg-background.png` from the real lockup, Geist and `ui/tokens.css`. The DMG picture is Hushy's dark canvas with the title bar's lockup and divider, a `--bg-surface` plinth behind the app and Applications icons, and a `--text-secondary` arrow. It is 1320 × 800 at 144 dpi so Finder shows it sharp at 660 × 400. If the icon positions or window size change, change `DMG` in `brand/installer.py` and `tauri.macos.conf.json` together.

## Signing

Neither installer is signed yet. Windows shows SmartScreen's "unknown publisher" warning. On macOS, set the `APPLE_*` secrets named in the workflow to sign and notarize (PRD risk "macOS security controls"); without them the app is signed ad hoc and the user allows it in System Settings.
