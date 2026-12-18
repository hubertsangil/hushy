---
name: hushy-design
description: Hushy design system (tokens, components, states, screens). Use when building, changing or reviewing anything visible in the app - window UI, a component, styling, theme, tray popup or icon, or on-screen text.
---

# Hushy design system

Black and white, Geist (tight only at title sizes and up), depth from gray steps. Source of truth: the Penpot file **Hushy - Desktop App** (pages: Page 1 with tokens and logo, Components, Screens). [`tokens.css`](tokens.css) and [`screens/`](screens/) are copies of it for when Penpot is not connected; where Penpot differs, Penpot wins and the copies get updated.

## Build order

1. Open the matching image in [`screens/`](screens/) and the component's entry in [`components.md`](components.md). Both read before writing markup.
2. Reuse an existing component. A new one is assembled from the rules below and added to `components.md`.
3. Style with the semantic variables from `tokens.css` (`--bg-*`, `--text-*`, `--action-*`, `--meter-*`, `--focus-ring`, `--border-*`). The raw `--color-*` steps are for theme definitions only, so that both themes work.
4. Done when the result passes every item under [Check](#check), in dark and light.
5. Sound for a control: see the `hushy-sound` skill (references from Openverse, sounds made with earshot).

## Rules

**Color.** Monochrome. Inversion is the only emphasis: `--action-bg` with `--action-text` means *on*, *selected*, or the one primary action of a view.

**Depth.** Three flat steps: `--bg-canvas` (window) → `--bg-surface` (panels, bars, cards) → `--bg-raised` (controls, fields, menus, dialogs). A control takes a step that differs from its container, so the secondary button inside a raised dialog uses `--bg-surface`. No shadows or gradients.

**Borders.** A 1 px `--border-strong` border means *selected*. The one exception is High contrast, which draws a 1 px `--border-strong` outline inside each filled control that is not selectable (buttons, fields, toggles, menus, dialogs, switches); tiles and rows that can be selected never get it, so there a line still means selected. The focus ring is 2 px `--focus-ring`, 3 px outside the control (`outline: var(--border-thick) solid var(--focus-ring); outline-offset: 3px`). The 1 px `--border-subtle` line appears only as a divider (title bar, menu sections, EQ grid). Everything else is borderless.

**State.** Every state reads without color or brightness: a changed label (Mute → Muted), a `!` with a sentence, a slash, a check mark, or a changed shape.

**Type.** Geist only, through the `.type-*` classes. Caption, body and subtitle have zero tracking; negative tracking starts at title size. Title and headline are weight 500. Bundle the font files with the app: Hushy makes no network requests, except the BlackHole download the user starts in Setup on macOS. `label` (13/500) is for control text, `body` (13/400) for sentences, `caption` (11) for field names and scales, `headline` for the one status line of a view, `title` for section and dialog headings.

**Text contrast.** `--text-primary` and `--text-secondary` pass 4.5:1 on all three backgrounds in both themes, also with High contrast (lowest: 6.2:1, `--text-secondary` on `--bg-raised` in light). `--text-disabled` does not (about 2:1 to 2.7:1): use it for disabled controls and inactive graphics, never for text someone needs to read. `npm run build` checks every pair (`scripts/contrast.mjs`; `npm run contrast` lists them).

**Spacing and shape.** Spacing from `--space-*`. Radius: 12 panels, dialogs and window; 8 controls; 6 items nested inside an 8 control with a 2-4 px inset; 4 small fields, thumbs and tooltips; full for toggles.

**Icons.** 16 px line icons, 1.4 stroke, `currentColor`. The mic mesh comes from the brand kit and follows `brand/GUIDE.md`.

**Voice.** Sentence case, plain words. A status is a short headline without a period, then one line saying what it means and what to do: "Microphone muted" / "Apps hear silence. Press Ctrl+Alt+M to unmute". Warnings start with `!`. Values always carry units (`+6.0 dB`, `120 ms`, `80%`, `3:1`). Hotkeys are `Ctrl+Alt+N` in text, `Ctrl + Alt + N` on keycaps, `Control+Option+N` on macOS.

## Layout

The window is 960 × 700. A 51 px title bar plus 1 px divider holds the lockup (left: the full 37-dot mark and the lowercase wordmark as one 28 px high drawing from `brand/kit/svg/lockup-horizontal-white.svg`), the Simple/Advanced switch (center, main views only), then test, settings, minimize and close (right). Sub-views (Setup, Test, Settings) show their name beside the lockup and replace the switch and tools with a Done button. Page margin is 16 in the main views and 48 in Settings and Test.

- **Simple view:** input meter and gain fader left, mic mesh and status centered with the preset pill under the sentence, output meter right, bottom bar with microphone, output device, Mute and Bypass.
- **Settings:** a General | Appearance switch in the title bar, where the Simple/Advanced switch is; it opens on General (`settings.png`). Appearance (`settings-appearance.png`, `settings-appearance-light.png`) has Theme and Accessibility over Keyboard.
- **Advanced view:** selectors and the three main buttons on top, Voice panel (Pad or Fine tune), then six equal strips in processing order (Input gain, Noise, Gate, Compressor, Limiter, Output).

Microphone, output and preset selectors and meters stay visible in both (in Advanced all three are in the top bar: Microphone 150, Output device 180, Preset 150 wide). Settings has no output device.

## Behavior

| Input | Result |
| --- | --- |
| Drag a fader | Value changes live; Shift gives fine steps |
| Scroll over a fader | 0.5 dB steps, or 1 for other units |
| Drag on the voice pad | Sets tone (across) and room (up) |
| Drag an EQ point | Sets frequency and gain; scroll over it sets Q |
| Double-click a control | Restores its default |
| Click a value | Type an exact number; Enter applies, Esc cancels |
| Tab and arrow keys | Reach and change every control |
| Click the mesh | Toggles noise cancellation |
| Esc | Closes a menu, a typed value, new keys or a dialog first; else closes Settings, Test or the cable step, as Done |
| Page Up / Page Down | Larger steps on faders and value fields (Q on an EQ point, room on the voice pad) |
| Close window | Audio keeps running; Hushy stays in the tray |

Meters update 30 times a second and the peak line holds 1 s. While noise cancelling is on, the mesh's rings follow the input level and its outer ring the noise removed. Setting changes apply at once.

## Not yet designed

Disabled states beyond "does not react", and the macOS window controls. Choose the quietest option that obeys the rules above, record it here, and tell the user it was a choice.

Choices so far:

- Voice pad control is a 24 circle, not a square. While it is held it scales to 115% in 160 ms on `--ease-out` and settles back when let go; EQ points scale to 112% while pressed. A drag never lags: it follows the pointer 1:1.
- Anything that resets to a default (double-click, Delete, and on the pad the Reset and spot buttons) sends the value to the engine at once and glides the picture there on `--ease-out` over 180 ms (a short hop) to 320 ms (across the whole range): the pad's circle moves in a straight line with the dot mesh swelling along it and its Tone and Room values counting; a fader's thumb, fill and number travel together; a value field counts its number (60 ms shorter); an EQ point and the curve glide to where the engine put the band. New input takes over from a glide at once, and the engine's echo is ignored until it ends. Reduce motion snaps all of it, with no scale. The shared timer is `ui/glide.ts`.
- The window grew from 640 to 700 tall and the title bar from 44 to 52 to give the Advanced view room: 16 between the top bar, Voice panel and strips; strips 320 high with 12 padding and 12 between them; value fields 24 high; title bar controls 36 (icon buttons 36 × 36, Simple/Advanced and General/Appearance switches 216 × 36, Done 36 high). Every button shows the pointer cursor (hover and press: see the state layer below). The title bar lockup replaces the typed name; the Penpot file and `screens/` still show 640 and 44 until they are redrawn.
- The mesh sentence reads "Click the mesh or press Ctrl+Alt+N"; while that hotkey is not available it reads "Click the mesh to turn it off" / "… on". Every hint names the keys the user chose, and drops them while they do not work.
- "Set up cable" opens the cable step of Setup on its own, without the step marks, Back or Continue; Done returns. Once the cable is found, its card reads "✓ <cable> is installed".
- The mic mesh has no hover state.
- The muted and bypass sentences read "Apps hear silence. Press Ctrl+Alt+M to unmute" and "… Press Ctrl+Alt+B to return", or "Click Muted" / "Click Bypassed" while that hotkey is not available.
- Mute fades over 5 ms and is remembered across restarts, so a muted user never goes live by starting Hushy. Bypass starts off.
- A clipping meter (`ui/meter.ts`) draws a 2 px `--action-bg` frame 3 px outside its track and an inverted 24 × 24 callout beside it, level with the top, with a 16 px warning-triangle icon and a tail pointing at the frame. The callout is inside the track, so it takes no room and covers no control; it opens to the right, or to the left on meters that have a scale. It pops in from 80% in 200 ms on `--ease-out`; Reduce motion shows it at once. Both last as long as "Clipping" (2 s after the last clipped sample) and read in grayscale by shape and text.
- A level bar rises at once and falls 30 dB a second; "Clipping" stays 2 s after the last clipped sample. The mesh dots run from 45% opacity at -60 dB to full at -18 dB.
- Mic mesh motion (`ui/mesh.ts`): its 37 dots are four hex rings (1, 6, 12, 18). While lit, each ring is a spring (stiffness 420, 340, 280, 220 from the center out; damping ratio 0.72, so a slight overshoot) that swells with the voice (+14%, +9%, +5%, +2% at -18 dB) and fades with it, so the center answers first and the edge trails. The outer ring also shrinks up to 10% and fades up to half as noise cancellation removes noise (full at 24 dB removed, smoothed over about a quarter second). Turning on ripples outward: each ring gets a push and lights 0, 40, 70 and 90 ms after the one inside it (250 ms); turning off dims every ring at once in 150 ms. Muted draws the slash from the bottom left in 200 ms (it pulls back in 150 ms) while the dots settle to 94%; bypass hollows the dots into 3-wide rings in 200 ms; while audio cannot run the rings drift 4-6% apart and stay there. Pressing it scales the mesh to 97% (120 ms). Curve: `--ease-out` (`cubic-bezier(0.23, 1, 0.32, 1)`). Nothing loops: the frame loop stops once every spring rests, and target changes under 0.6% scale or 2% opacity are ignored, so a quiet or steady room draws no frames. Values come only from the 30 Hz meter reading.
- Hover and press are one state layer (`--state-hover`, `--state-press` in `tokens.css`: 7% and 11% dark, 7% and 12% light; the press is capped so `--text-secondary` stays 4.5:1, which `scripts/contrast.mjs` checks). A control's own fill moves that far toward its own text color (toward `--action-text` for an inverted fill; see-through controls fill faintly), so raised, surface and inverted controls all answer the same way in both themes, with no new gray steps. Hover fades in over 150 ms; a press shows at once. Applies to buttons, small buttons, dropdowns, icon buttons, keycaps, toggles, theme tiles, microphone and preset rows, the tray's noise card and presets, and the Test play button. Value fields (`.field`, `.pad-field`) answer hover only, since a click types. Switcher options take `--text-primary` on hover and dim to `--text-secondary` while pressed. A hovered preset row gets the fill but never a border (a border means selected). Fader thumbs grow to 108% on hover and 115% while dragged, EQ points to 106% (112% pressed), the pad circle to 108% (115% dragged); their cursors are grab and grabbing. Disabled controls do not answer. Reduce motion drops the scaling and keeps the color fades. High contrast outlines are unchanged.
- Pressing a button, small button, dropdown, icon button scales it to 97% (theme tiles and microphone rows 98%) in 160 ms on `--ease-out`; disabled controls and Reduce motion do not move.
- A switch's thumb slides in 200 ms on `--ease-out` and its colours fade in 150 ms; while pressed the thumb stretches 20% toward the side it will move to. Reduce motion keeps only the fade.
- Two-option switchers have one pill that slides to the pressed option in 200 ms on `--ease-out`; the labels' colour fades in 150 ms. Reduce motion moves the pill at once.
- A dropdown's menu grows from its button (97% and 4 px, fading in) in 150 ms on `--ease-out`; it closes at once. Reduce motion fades only.
- Changing theme spreads the new theme in a circle from the chosen tile (the click, or the focused tile for arrow keys) in 400 ms on `--ease-out`. Reduce motion crossfades in 150 ms.
- The delete dialog fades in from 96% in 200 ms on `--ease-out` with its backdrop, and leaves in 150 ms. Reduce motion fades only.
- 'You are ready' plays the turn-on ripple once (300 ms, rings 0/40/70/90 ms, outer ring overshoots to 103%); a newly reached step mark fills from the left in 250 ms. Reduce motion fades the mesh in over 200 ms and fills marks at once.
- A microphone that clips by itself reads "! Your microphone is too loud. Lower its level in your sound settings"; clipping added by gain reads "! Your voice is too loud. Lower the gain".
- The gain fader's default (double-click) is 0 dB and noise strength starts at 100%; the first preset sets the gain to +6 dB. While a processor is off its fader is dimmed and reads "Off".
- Advanced view: the six strips (Input gain, Noise, Gate, Compressor, Limiter, Output) fill the bottom, under the EQ panel. It has no headline, so a line over the EQ graph says only what needs attention.
- Gate: off by default, so the first preset sounds like the setup it replaces; -45 dB, attack 3 ms, hold 120 ms, release 150 ms once on. Threshold runs -80 to 0 dB, attack 0.1 to 100 ms, hold 0 to 1000 ms, release 10 to 1000 ms. It sits after the EQ and before room, and closes to silence. Its "Level" meter shows what it listens to.
- Compressor: off by default, like the gate; -18 dB, 3:1, attack 10 ms, release 120 ms, makeup +3 dB once on. Threshold runs -60 to 0 dB, ratio 1:1 to 20:1, attack 0.1 to 100 ms, release 10 to 1000 ms, makeup 0 to +24 dB. Its strip has three narrow columns (Thresh., Ratio, Reduction).
- Limiter: off by default; ceiling -1 dB, release 50 ms. Ceiling runs -24 to 0 dB, release 1 to 1000 ms. It comes after room and is the last stage that changes the level, so no sample sent goes over the ceiling. It does not look ahead, so it adds no delay.
- A "Reduction" meter shows gain reduction from the bottom up, 24 dB filling it, without a number.
- A value field that can be changed takes a typed number (Enter applies, Esc cancels), Up and Down, the wheel, and double-click for its default.
- Voice panel: opens on Pad; the last view is remembered. Values, spots and keys are in [`docs/voice-pad.md`](../../../docs/voice-pad.md). Images: `advanced.png` (Pad), `advanced-fine-tune.png`.
- EQ (Fine tune): five bands, ±12 dB (the height of the graph), Q 0.1 to 10. The graph spans 20 Hz to 20 kHz. All bands start flat: low shelf 100 Hz, peaks 250 Hz, 1 kHz and 4 kHz, high shelf 8 kHz. Band 3 starts selected and the tooltip stays on the selected band; its values are clicked to type one. Every point sits on the curve (all bands plus tone), and the window draws that curve itself (`ui/curve.ts`) so it never trails a dragged point; a dragged point keeps up with the pointer. The tooltip shows the band's own gain, under the point for a cut. A pass filter's point moves only sideways and shows no gain. While the EQ is off the curve is dashed and dimmed.
- A focused EQ point moves with the arrow keys (0.5 dB, about a twelfth of an octave; Shift for fine), takes Page Up/Down for Q and Delete to reset. Shift-drag moves a fifth as far.
- The "Removed" meter runs from 0 to 40 dB. The output "Peak" field holds the highest level for 3 s.
- A fader also takes Page Up/Down, Home, End, and Delete for its default. A click on the track jumps there; Shift-drag moves a fifth as far.
- While Hushy is the default microphone, a caption under the mesh sentence reads "Apps using another microphone? Choose CABLE Output in them".
- The cable step's footnote credits VB-Audio and says VB-CABLE is donationware, as its license requires.
- On macOS the cable step installs BlackHole 2ch itself: steps "Click Install BlackHole." and "Type your Mac password when macOS asks.", the button "Install BlackHole" (it reads "Downloading…", then "Installing…", disabled, while it runs; "Try again" after a failure), and a footnote crediting Existential Audio (GPL-3.0) and saying Hushy downloads it from existential.audio on the click. A failure shows one `!` line under the card; closing the password prompt shows nothing. If the device has not shown 5 s after installing, the `!` line asks for a restart of the Mac. Elsewhere the Mac names the cable's microphone "BlackHole 2ch" where Windows says "CABLE Output".
- First start (no microphone chosen yet, also after closing the window mid-way) opens Setup as a guide: Pick your microphone, Add the virtual cable, You are ready. The cable step is there only while the cable is missing at the start of the guide, and the marks and "Step n of 2" then count two steps. Setup has Back and Continue in place of Done; "Start using Hushy" ends it.
- Pick your microphone lists every microphone but the cable's own end. A click or the arrow keys pick a row; Continue chooses it. The second line is the sample rate ("48 kHz") or "Bluetooth hands-free, low quality". Each row's bar runs from -60 dB (empty) to 0 dB, rises at once and falls 30 dB a second. With Equalizer APO installed, a `!` line under the rows says "Equalizer APO is installed. Turn it off for this microphone in its Configurator, so your voice is not processed twice".
- You are ready names the cable's microphone by its full name ("CABLE Output (VB-Audio Virtual Cable)"). While Hushy is the default microphone the sentence reads "Apps using the default microphone hear Hushy. In the others, choose this one once:". With no cable it reads "Almost ready" / "! Apps cannot hear Hushy until you add the virtual cable", without the name.
- A Bluetooth hands-free microphone in use puts "! Bluetooth hands-free sounds low quality. Use a wired or USB microphone if you can" in the status sentence.
- Presets: one is always in use, and every change goes into it, so there is no Save. The first is "Calls" (noise cancellation, +6 dB, -7 dB at 6 kHz, Q 0.71). An update from a version without presets keeps the sound as "My old setup", in use. New preset copies the sound in use and puts the copy in use; Duplicate (named "<name> copy", after its row) and Import add a row and leave the sound alone. A taken name gets a number ("Calls 2"). Each microphone remembers its preset, which is what "Settings are saved for each microphone" under the Presets panel means. A microphone used for the first time gets its own copy of the preset in use, named after it ("Webcam", or "Webcam 2" if taken); the first microphone takes the preset in use as it is. Microphones share a sound only when the user picks the same preset for both. A microphone from before presets takes the preset with its sound, or gets one named after it. A presets file that cannot be read is never written over, and microphones keep the preset they had: the `!` line says so until Hushy starts again. Deleting the preset in use, or one another microphone uses, moves to the first preset. The last preset cannot be deleted: its Delete is dimmed and says why on hover.
- Rename turns the row's name into a field: Enter or leaving it applies, Esc cancels. Export saves the preset in use; a failed import or export shows a `!` line under the Presets panel.
- Settings holds Hotkeys over General (Start when the computer starts, the sentence "Closing the window keeps the audio running.") on the left, and Presets on the right. Start with the computer is off until the user turns it on; the toggle reads the system's setting each time Settings opens, and a failure shows a `!` line under it. The output device is on the main screens, not in Settings: the Simple bottom bar holds Microphone and Output device, the Advanced top bar Microphone, Output device and Preset. In Simple the preset is a pill under the status sentence (hidden while the cable is missing, where "Set up cable" takes its place), and its menu shows the next-preset key ("Ctrl+Alt+P for next") on the right of the heading row; there is no always-visible key hint. The output menu's footer says "Apps listen to the virtual cable. In your apps, choose CABLE Output as the microphone."
- A dialog's backdrop is `--bg-canvas` at 70% opacity, rounded like the window.
- Test (`test-clip.png`) opens from the headphones button in the title bar, left of Settings. The 64 circle is the one primary action and changes with the clip: Record (dot) with no clip, Stop recording (square) while recording, Play clip (triangle), Stop (square) while playing. Record again and Delete clip show only once there is a clip; Delete clip also throws away a recording in progress. Raw/Processed is 248 × 40, starts on Processed each run, and switches a playing clip at the same place with a 5 ms fade.
- The waveform has 100 bars, height by loudness from -60 dB (a 4 px dot) to 0 dB. While recording it spans the 30 s limit and fills from the left, with the playhead at the end of what is recorded; while playing, the part still to play is dim; at rest the whole clip is bright and there is no playhead. Left time is where it is, right time the length (0:30 while recording or empty).
- The sentence under "Hear yourself" turns into "Recording. It stops by itself after 30 seconds.", or a `!` line when the clip cannot record or play, or while Bypass is on ("! Bypass is on, so a new recording sounds raw in both."). The caption at the bottom says the clip plays on the speakers or headphones and stays in memory. Done ends a recording or playback; the clip stays until Hushy quits.

- Tray icon: the engine picks one state, error first (no audio runs, or no virtual cable), then muted (it wins over bypass, as for the sound), then bypass, else on. Noise cancellation off still shows on. The tooltip says the state in words ("Hushy: Microphone muted"). White drawings on a dark taskbar, black on a light one, black as a template in the macOS menu bar. `python brand/kit.py tray` exports all four states (`brand/tray-proof.png` shows them).
- Tray popup (`tray-popup.png`): the noise card's second line names the noise hotkey ("Ctrl+Alt+N"), or reads "Click to turn it off" / "… on" while it is not available. While the icon shows error, that line is `!` and the window's headline ("! Microphone disconnected"); a warning while running replaces it too. Mute and Bypass read Muted and Bypassed when on, without icons, as in the image. More presets than fit scroll. Esc or a click elsewhere closes the popup; it is built once at start and hidden, not closed, between uses, so a right click shows it at once (building it on each click made a quick second click close it half open). It is 264 × 368; a left click on the icon opens the window and a right click opens the popup with its bottom left corner at the cursor, kept inside the work area. Open Hushy opens or raises the window; Quit stops the audio and gives back the default microphone.
- Hotkeys: defaults Ctrl+Alt+N (noise), M (mute), P (next preset), B (bypass); the same keys read Control+Option on macOS, and the Windows key reads Win (Command on macOS). A keycap click shows "Press new keys…"; the next key with Ctrl, Alt or Win is taken, and Esc, Tab or leaving the keycap keeps the old keys. Keys another Hushy hotkey has, or another app holds, are refused with a `!` line under the list ("! Ctrl+Alt+M is already the Mute mic hotkey. Choose different keys." / "! Ctrl+Alt+K is used by another app. Choose different keys.") and the old keys keep working. A hotkey another app held when Hushy started keeps its keys, does nothing, and is named in that line until the user picks keys again (the same keys try again).
- Appearance: Dark is the default; Light; System follows the computer, also when it changes while Hushy runs. High contrast and Reduce motion start off. The engine remembers all three in `settings.json`, the same for every microphone; the tray popup takes the window's theme. The theme tiles are a radio group: Tab reaches the chosen one, the arrow keys move and choose. Each tile draws its theme in that theme's own raw colors, with a `--color-gray-500` frame in both themes, as designed.
- High contrast raises `--text-secondary` to gray-300 (dark) or gray-700 (light) and `--border-strong` to gray-400 or gray-600, and adds the control outlines (see Borders). Reduce motion keeps the mic mesh still and at full brightness instead of following the voice, with no ripple, drift, press scale or slash draw: states change by fading alone. The meters still move, since they show the level.
- Light theme screens use the semantic variables unchanged; each screen was checked in light with the browser stand-in engine (`npm run dev`, then `/?theme=light&scene=muted`; scenes are listed in `ui/dev-engine.ts`).
- The last preset's dimmed Delete also loses its fill, so it does not read as unavailable by brightness alone.
- Value fields take Page Up/Down for ten steps, and Delete restores the default while the whole value is selected (as it is on focus). The voice pad takes Page Up/Down (room) and Home/End (tone) for larger steps.
- Started by the computer, Hushy opens in the tray without the window. Starting Hushy again while it runs opens the window of the one already running.

## Check

- Only semantic variables and `.type-*` classes; no literal colors or font settings.
- One inverted primary action at most, besides controls that are on.
- Every state readable in grayscale with labels and shapes alone.
- Every control reachable by keyboard with a visible focus ring, with an accessible name.
- Compared side by side with its image in `screens/`.
