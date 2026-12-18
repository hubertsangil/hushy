# Components

Sizes in px. Variable names are from `tokens.css`. Image names are in `screens/`.

States: every component below also has hover and pressed states, which are not in the images. They are one shared rule (a fill moves toward its text color by `--state-hover` / `--state-press`; draggable shapes grow), described in `SKILL.md` under "Choices so far". Do not give a new component its own.

## Buttons and switches

| Component | Size | Off / default | On / primary | Notes |
| --- | --- | --- | --- | --- |
| Button | h 40 (36 in title bar), radius 8, label type | `--bg-raised`, `--text-primary` | `--action-bg`, `--action-text` | Icon 16 at x 20, text 10 after it |
| Mute / Bypass | 112 × 40 | "Mute", "Bypass" | "Muted" (mic-off icon), "Bypassed" | `aria-pressed` |
| Noise button (Advanced) | 144 × 40 | | "Noise cancel on" with mesh glyph | |
| Small button | 56 × 28, radius 6, caption | `--bg-raised` | | Preset row Delete |
| Text action | caption | `--text-secondary`, no fill | | Duplicate, Rename |
| Toggle | 36 × 20, full; knob 14, inset 3 | track `--bg-raised`, knob `--text-secondary` left | track `--action-bg`, knob `--action-text` right | `role="switch"` |
| Segmented switch | h 32, track radius 8; segment radius 6, inset 2 | track `--bg-surface`, text `--text-secondary` | segment `--action-bg` | Simple/Advanced and General/Appearance 200 wide; Raw/Processed; Pad/Fine tune (h 28, inset 2, track `--bg-canvas`); EQ filter type (h 28, inset 2, track `--bg-canvas`) |
| Play button | circle 64, icon 20 | | `--action-bg` | Test clip: Record (dot), Stop (square), Play clip (triangle); the label names the action |

## Fields and menus

| Component | Spec |
| --- | --- |
| Dropdown | 240 × 40, radius 8, `--bg-raised`; caption label over label-type value at x 12; chevron right, `--text-secondary`. A missing device reads `! USB Microphone (missing)` |
| Menu | 240 wide (a note under the rows is optional: the output menu's "Apps listen to the virtual cable…"), radius 8, `--bg-raised`, caption heading; rows 232 × 34, radius 6, inset 4; highlighted row `--bg-surface`; check mark on the current item; past twelve rows it scrolls under a drawn thumb (4 wide, full radius, 2 from the right edge, `--text-disabled`, `--text-secondary` on hover or drag), never a native scrollbar |
| Preset pill | Simple view only: h 32, 120 wide for "Calls" (auto), radius 8, `--bg-raised`, caption "Preset" then the name in label type, chevron; centered 16 under the status sentence (95 under the mesh), hidden while the cable is missing. No key hint beside it: the menu shows "Ctrl+Alt+P for next" right-aligned on its heading row. Menu opens upward, centered on the pill |
| Value field | strip width × 24, radius 4, `--bg-raised`; caption name left (`--text-secondary`), value right |
| Keycap | 156 × 32, radius 6, `--bg-raised`; recording: inverted with "Press new keys…". Unavailable key: `!` sentence under the list. `ui/hotkeys.ts` |
| Selectable row | radius 8 (preset, h 48) or 12 (microphone, 600 × 72); selected: `--bg-raised` plus 1 px `--border-strong`, and a filled radio or "In use"; unselected microphone row: `--bg-surface` |
| Radio | circle 18, 1 px `--text-primary` ring; selected adds a 10 dot |
| Theme tile | 120 × 136, radius 8, `--bg-raised`; 96 × 72 drawing of the theme 12 from the top, label 18 under it; selected: 1 px `--border-strong` and "✓ Dark". Three in a `radiogroup`, 8 apart. `ui/appearance.ts` |
| Key list | `dl` rows of body text and a 152 × 32 keycap that is not a button, 10 apart (Settings, Keyboard) |

## Audio controls

| Component | Spec |
| --- | --- |
| Fader (vertical) | track 4 wide, radius 2, `--meter-track`; fill `--meter-fill`; thumb 28 × 14, radius 4, with a 16 × 2 line in `--action-text`; value below in label type; zero tick 24 × 2 `--border-strong` |
| Level meter (vertical) | 8 wide, radius 4; track `--meter-track`, level `--meter-fill`, peak line 8 × 2; scale 0 / -24 / -60; reading below |
| Level meter (horizontal) | 8 high, radius 4 (tray, setup rows) |
| Meter readings | dB value, `Clipping` (with an inverted `!` box above the meter), `No input`, `Silent` |
| Voice pad | 496 × 160, radius 12, `--bg-canvas`; dot grid 20 × 22 pitch, dots 2 `--text-disabled`, swelling to 7 `--text-secondary` near the circle; circle 24, `--action-bg`, 115% while held; neutral mark a 14 ring; caption labels Warm, Bright, More room, Neutral |
| Voice readout | subtitle sentence; two value fields 184 × 28 (Tone, Room); spot buttons 88 × 32, radius 8, label type; tone preview curve 160 wide; Hold to compare 128 × 32, Reset 72 × 32 |
| EQ graph | grid 1 px `--border-subtle`, ±12 dB, log frequency 50 Hz to 10 kHz labels; curve `--text-primary`; points 18 circle, `--bg-raised` with 1 px ring and band number; active point inverted with a 30 ring; tooltip 172 × 24, radius 4, inverted: `6.0 kHz  -7.0 dB  Q 0.71` |
| Processor strip | six equal columns (about 145) × 320, 12 padding, 4 between rows, radius 12, `--bg-surface`; label-type name and toggle on top; faders and meters; value fields at the bottom |
| Waveform | bars 4 wide, radius 2, 8 pitch; played `--text-primary`, unplayed `--text-disabled`; 2 px playhead |

## Mic mesh

The hero control on the Simple view: a 300 circle in `--bg-surface` holding the `full` brand symbol (37 dots) at 269, centered, grouped as four hex rings (1, 6, 12, 18 dots) that move on their own; motion values are under Choices in `SKILL.md`. It is a button (`aria-pressed`, toggles noise cancellation) with the status headline 22 below.

| State | Dots | Extra | Headline |
| --- | --- | --- | --- |
| Noise cancelling on | `--text-primary` | rings swell and brighten with the voice, center first; outer ring shrinks and fades with noise removed | Noise cancelling on |
| Noise cancelling off | `--text-disabled` | | Noise cancelling off |
| Bypass | `--text-disabled` | dots hollow into rings, 3 wide | Bypass on |
| Muted | `--text-disabled` | 45° slash: 8 wide `--text-primary`, radius 4, over a 20 wide `--bg-surface` halo, 272 long; dots at 94% | Microphone muted |
| Mic disconnected | `--text-disabled` | rings drift 4-6% apart (any state where audio cannot run) | Microphone disconnected |
| No virtual cable | `--text-disabled` | primary button "Set up cable" | Virtual cable not found |

## Surfaces

| Component | Spec |
| --- | --- |
| Bottom bar | 928 × 84, radius 12, `--bg-surface`, 16 padding |
| Card / panel | radius 12, `--bg-surface`; `title` heading 11 above it in Settings, 28 under the title bar |
| High contrast outline | 1 px `--border-strong` inside each filled control that is not selectable (`box-shadow: inset`), so nothing moves and the focus ring stays. Not on tiles or rows that can be selected |
| Dialog | 360 wide, radius 12, `--bg-raised`, 24 padding; `title` question, `--text-secondary` consequence; buttons 96 × 40 right: Cancel (`--bg-surface`), confirm (primary). Modal over a `--bg-canvas` backdrop at 70% |
| Tray popup | 320 × 420, radius 12, `--bg-surface`; inverted 288 × 72 noise card (`--bg-raised` and `--text-disabled` dots while off) with the 19-dot mesh at 40; Mute and Bypass 138 × 40; input level; preset rows h 32, radius 8, in use `--bg-raised` with check; divider; Open Hushy, Quit (`--text-secondary`). `ui/tray.html` |
| Setup step | three 20 × 4 progress marks (two without the cable step) and "Step n of 3", centered headline and sentence, 600 wide content, Back (112 × 40) bottom left, primary bottom right (160 × 40). `ui/setup.ts` |

## Tray icon

Mesh from `brand/kit/tray/` (always the full 37 dots, even at 16 px): `tray-<color>-<size>.png` for **on**, `tray-<color>-<state>-<size>.png` for **muted** (slash with a gap around it), **bypass** (dots as rings) and **error** (`!` badge with a gap, bottom right), as in `tray-icons.png`. Sizes 16, 20, 24, 32, 44; the app picks the smallest at least 16 × the display scale, and 44 on macOS. Made by `python brand/kit.py tray`.
