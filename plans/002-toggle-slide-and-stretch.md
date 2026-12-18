# 002 — Slide the switch thumb, and stretch it while pressed

- **Status**: DONE (applied 2026-12-18 to the working tree, uncommitted)
- **Commit**: d0c729f
- **Severity**: MEDIUM
- **Category**: Missed opportunities / Interruptibility
- **Estimated scope**: 1 file (`ui/app.css`), ~25 lines changed

## Problem

The switch (`.toggle`, used for the six Advanced strips, the Voice panel, Autostart, High contrast and Reduce motion) jumps between states. Its thumb moves by changing `left`, with no transition, and the track colour snaps:

```css
/* ui/app.css:1387-1413 — current */
.toggle {
  position: relative;
  width: 36px;
  height: 20px;
  border-radius: var(--radius-full);
  background: var(--bg-raised);
}

.toggle::after {
  content: "";
  position: absolute;
  top: 3px;
  left: 3px;
  width: 14px;
  height: 14px;
  border-radius: var(--radius-full);
  background: var(--text-secondary);
}

.toggle[aria-checked="true"] {
  background: var(--action-bg);
}

.toggle[aria-checked="true"]::after {
  left: 19px;
  background: var(--action-text);
}
```

## Target

- The thumb moves with `transform: translateX(16px)` (composited), not `left`, over 200 ms on `--ease-out`. Colours fade in 150 ms.
- While pressed, the thumb stretches 20% wider **toward the side it will move to**: from the left edge when off, from the right edge when on. Releasing slides it across and lets the stretch settle in the same motion. This is the one playful detail.
- Transitions, not keyframes, so flicking the switch fast retargets smoothly.
- Reduce motion: the thumb changes side at once with no stretch, and only the colours fade.

```css
/* target — replaces ui/app.css:1387-1413 */
.toggle {
  position: relative;
  width: 36px;
  height: 20px;
  border-radius: var(--radius-full);
  background: var(--bg-raised);
  transition: background-color 150ms ease;
}

/* The thumb slides across, and while pressed stretches toward where it will go. */
.toggle::after {
  content: "";
  position: absolute;
  top: 3px;
  left: 3px;
  width: 14px;
  height: 14px;
  border-radius: var(--radius-full);
  background: var(--text-secondary);
  transform-origin: left center;
  transition:
    transform 200ms var(--ease-out),
    background-color 150ms ease;
}

.toggle:active::after {
  transform: scaleX(1.2);
}

.toggle[aria-checked="true"] {
  background: var(--action-bg);
}

.toggle[aria-checked="true"]::after {
  background: var(--action-text);
  transform: translateX(16px);
  transform-origin: right center;
}

.toggle[aria-checked="true"]:active::after {
  transform: translateX(16px) scaleX(1.2);
}
```

```css
/* target — add to the Reduce motion block at the end of ui/app.css */
:root[data-motion="reduce"] .toggle::after {
  transition: background-color 150ms ease;
}

:root[data-motion="reduce"] .toggle:active::after {
  transform: none;
}

:root[data-motion="reduce"] .toggle[aria-checked="true"]:active::after {
  transform: translateX(16px);
}
```

## Repo conventions to follow

- Easing token: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` (`ui/app.css:5`). Colour fades in this file use plain `ease` at 150 ms — exemplar `ui/app.css:296` (`.mesh .ring { transition: color 150ms ease; }`).
- Reduce motion is `:root[data-motion="reduce"]`, with rules at the end of `ui/app.css`. Its stated rule: "States change by fading alone."

## Steps

1. In `ui/app.css`, replace the four rules `.toggle`, `.toggle::after`, `.toggle[aria-checked="true"]`, `.toggle[aria-checked="true"]::after` (around `:1387-1413`) with the first target block.
2. Append the second target block to the end of `ui/app.css`.
3. Check `ui/app.css` for other rules targeting `.toggle::after` (`grep -n "toggle" ui/app.css`). At d0c729f the only other one is `.eq:not(.fine) .toggle { margin-left: auto; }`, which stays. If a rule sets `left` on the thumb, STOP and report.

## Boundaries

- Do NOT touch `ui/tray.css` (the tray has its own switches).
- Do NOT change TypeScript; `aria-checked` is already set by the existing code.
- Do NOT change sizes or colours.
- Record the choice in `.claude/skills/hushy-design/SKILL.md` under "Choices so far": "A switch's thumb slides in 200 ms on `--ease-out` and its colours fade in 150 ms; while pressed the thumb stretches 20% toward the side it will move to. Reduce motion keeps only the fade."

## Verification

- **Mechanical**: `npm run build` passes.
- **Feel check**: `npm run dev` → Advanced view (or Settings → Appearance), then:
  - Press and hold an off switch: the thumb widens to the right, its left edge stays put. Release: it slides right and settles round.
  - Press and hold an on switch: the thumb widens to the left. Release: it slides left.
  - Click a switch five times quickly: the thumb never jumps back to an end to restart; it reverses from where it is.
  - Tab to a switch and press Space: same motion (keyboard press triggers `:active` in Chromium/WebView2).
  - DevTools Animations panel at 10%: the slide starts fast and settles; no colour lags noticeably behind the thumb.
  - Turn on Reduce motion: the thumb changes side instantly with no stretch; the track colour still fades.
- **Done when**: no `left: 19px` remains, the thumb slides and stretches, and Reduce motion keeps only the colour fade.
