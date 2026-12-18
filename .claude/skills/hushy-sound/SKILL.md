---
name: hushy-sound
description: Sound design for Hushy UI components. Use when choosing, making, comparing or tuning a sound for a control (pad, fader, toggle, dropdown, tray, status) or searching Openverse for reference recordings.
---

# Hushy sound design

Two tools. Openverse finds CC-licensed **references** to listen to and measure against. earshot **makes** the sounds we ship and hears them. Openverse audio is never shipped or copied into the app. Only earshot output is.

## Tools

| Need | Command |
|---|---|
| Find references | `npm run sounds -- search "soft toggle click" --license cc0,by --length shortest --n 10` |
| Keep one | `npm run sounds -- get <id>` (writes `inspo/sounds/openverse/<id>.<ext>` and logs it in `ATTRIBUTION.json`) |
| Make a candidate | `earshot make "a soft toggle click" -o inspo/sounds/work/toggle.wav` (or MCP `make`) |
| Steer it | add adjectives (softer, darker, drier), `--pitch`, `--dur`, `--seed`, `--n 4` for takes, `--bright` .. `--motion` in -1..1 |
| Hear it | `earshot describe FILE`, `earshot match FILE "a soft wooden tick"` |
| Compare to references | `earshot compare FILE --refs inspo/sounds/openverse/*.mp3` (needs two or more refs) |
| Whole family | `earshot make --set ui --theme soft -o ui/sounds --format webm,mp3` |
| Edit by recipe | `earshot recipe --example`, then `earshot make --recipe x.json -o out.wav` |

`--license cc0` is the safe default for references. Any other licence needs its attribution kept in `ATTRIBUTION.json`. The `sound_effect` category filter returns nothing for Freesound items, so search by words and `--length` instead.

## Workflow

1. Name the moment (what the user did, what came of it) and decide if it needs a sound at all. Most do not. Never sound anything that happens by itself or continuously (meters, hover, scrolling).
2. Search Openverse for two or more references, keep the closest, and listen to what they have in common (`describe` the refs: attack, decay, brightness).
3. Make 3-4 candidates with earshot, then `compare` them with the refs and `describe` for peak, attack and decay.
4. Pick one, tune with adjectives or a recipe, and keep the family consistent: same theme, same pitch centre, same loudness.
5. Export `webm,mp3`. Keep the earshot default loudness (-1 dBTP, no louder than -14 LUFS), and quieter for frequent sounds.
6. Wiring: see Vocabulary below. There is no mute setting in the UI yet (`hushySound(false)` in the console); add one before release.

## Files

- `inspo/sounds/` is git-ignored: references (`openverse/`) and work-in-progress renders.
- Shipped sounds live in `ui/public/sounds/` (copied from `inspo/sounds/work/synth/` after rendering).
- Credentials are optional. `OPENVERSE_CLIENT_ID` and `OPENVERSE_CLIENT_SECRET` in `.env` (git-ignored) raise the rate limit.

## The profile

One voice: a damped noise knock (low body), a soft band-passed click, a faint noise crackle, a short dark room. Nothing is a sine ring or a bell, so nothing "tings". Every sound is **rendered by `scripts/sounds/thock.mjs`** (`node scripts/sounds/thock.mjs`, then copy to `ui/public/sounds/`); the numbers per sound are in its `SOUNDS` table, so a new sound is one entry. Haptic length: 70 to 380 ms, most under 200. Rising pitch means on or open, falling means off or close, heavier means power.

## Vocabulary, and where it plays

Controls never call `play` for the common cases. `ui/sound.ts` reads the markup on press (and on the click a keyboard makes):

| Sound | Plays for |
| --- | --- |
| `primary` | the main action: New preset, Continue, Delete in the dialog (low, bodied, 220 ms) |
| `tap` | any other button: Import, Export, Back, Cancel, Open and Quit in the tray (a dry tick) |
| `light` | icon buttons and text actions: title bar, Duplicate, Rename (highest, 50 ms) |
| `select` | a segmented switch (a segment already shown stays silent), a radio, a theme tile, a menu option |
| `on` / `off` | a `role="switch"` toggle, Mute, Bypass, a hotkey keycap starting or stopping, Record and Stop |
| `power-on` / `power-off` | controls marked `data-sound="power"`: the mic mesh, the Noise button, the tray noise card |
| `open` / `close` | a menu, a dialog |
| `step` | a menu row by keyboard, a value field or band by arrow keys or wheel |
| `grab` | pressing a fader thumb or an EQ band |
| `dot-00` to `dot-23` | dragging: the pad's dots, a fader, an EQ band. One per cell crossed, low to bright (`scrubber()`) |
| `detent` / `edge` | crossing a fader's default, or Neutral on the pad; reaching an end |
| `reset` | Reset, double-click, Delete |
| `confirm` / `deny` | a typed value taken, or refused; a hotkey saved. Any `.warning` that appears plays `deny` |
| `done` | an element with `data-sound-show="done"` appearing (setup's last step) |
| `press` / `release`, `spot-*` | the voice pad's Hold to compare and the four spots |

Purpose decides the sound, and sounds differ on four things: register (`f0`), texture (`tone` pitched body, `thump` noise body, `click` top), length, and gesture (one hit, a rising pair for on and confirm, a falling pair for off and deny, three rising for done). If two roles sound alike, change one of those, and measure with `earshot measure`.

Opt out with `data-sound="off"` on a control that plays its own (the pad, the dropdown, EQ bands). A new button needs no sound code: it gets `tap`. A new toggle with `role="switch"` gets on and off.

In development `window.__played` lists the names played, for checking which control made which sound.
