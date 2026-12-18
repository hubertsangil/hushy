# 001 — Add press feedback to every pressable control

- **Status**: DONE (applied 2026-12-18 to the working tree, uncommitted)
- **Commit**: d0c729f
- **Severity**: MEDIUM
- **Category**: Missed opportunities / Physicality
- **Estimated scope**: 1 file (`ui/app.css`), ~20 lines added

## Problem

Only the mic mesh answers a press (`ui/app.css:254-267`). Every other control in the window — buttons, small buttons, dropdown buttons, icon buttons, theme tiles and microphone rows — changes nothing at the moment it is pressed, so clicks feel unheard.

```css
/* ui/app.css:110 — current, no transition, no :active */
.button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: var(--size-control-md);
  padding: 0 var(--space-5);
  border-radius: var(--radius-md);
  background: var(--bg-raised);
  color: var(--text-primary);
}
```

The same is true of `.icon-button` (`ui/app.css:75`), `.dropdown-button` (`:1437`), `.small-button` (`:1694`), `.theme-tile` (`:1816`) and `.mic-row` (`:516`).

## Target

The same press language as the mesh: scale to 97% in 160 ms on `--ease-out`. The large surfaces (`.mic-row` is 600×72, `.theme-tile` is 136 tall) use 98%, because 97% on something that large reads as a visible shrink rather than a press. Disabled controls do not move. Reduce motion drops the scale.

```css
/* target — add after the .theme-tile rules, before the High contrast block */
/* Press feedback: controls answer a press as the mesh does (97%, 120-160 ms).
   The large rows and tiles move less, so they read as pressed, not shrunk. */
:is(.button, .small-button, .dropdown-button, .icon-button, .theme-tile, .mic-row) {
  transition: transform 160ms var(--ease-out);
}

:is(.button, .small-button, .dropdown-button, .icon-button):active:not(:disabled) {
  transform: scale(0.97);
}

:is(.theme-tile, .mic-row):active {
  transform: scale(0.98);
}
```

```css
/* target — add to the Reduce motion block at the end of ui/app.css */
:root[data-motion="reduce"]
  :is(.button, .small-button, .dropdown-button, .icon-button, .theme-tile, .mic-row) {
  transform: none;
  transition: none;
}
```

## Repo conventions to follow

- The only easing token is `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` in `ui/app.css:5`. Use it; add no new curve.
- Exemplar to imitate: `ui/app.css:254-267` (`.mesh { transition: transform 120ms var(--ease-out); }` and `.mesh:active { transform: scale(0.97); }`).
- Reduce motion is the app setting `:root[data-motion="reduce"]` (set in `ui/appearance.ts:31`), **not** `@media (prefers-reduced-motion)`. Its rules live at the end of `ui/app.css` (from `:1945`).

## Steps

1. In `ui/app.css`, find the end of the `.theme-tile` rules (the `.theme-tile:not([aria-checked="true"]) .theme-check` rule, around `:1833`). After the theme-related rules and **before** the High contrast block (the `:root[data-contrast="more"]` selector around `:1920`), paste the first target block above, comment included.
2. At the very end of `ui/app.css`, after `:root[data-motion="reduce"] .mesh .slash path { … }`, paste the second target block.
3. Search `ui/app.css` for any existing `transform` on these six classes (`grep -n "transform" ui/app.css`). At commit d0c729f there are none; if one now exists, STOP and report.

## Boundaries

- Do NOT add press scale to `.mesh` (it has its own), `.toggle` (plan 002), `.segmented button` / `.eq-views button` (plan 006), `.eq-point`, `.fader-*`, `.pad-*` drag surfaces, or `.keycap`.
- Do NOT add hover effects.
- Do NOT touch `ui/tray.css` (the tray popup is out of scope).
- Do NOT change markup or TypeScript.
- Record the choice in `.claude/skills/hushy-design/SKILL.md` under "Choices so far", one line: "Pressing a button, small button, dropdown, icon button scales it to 97% (theme tiles and microphone rows 98%) in 160 ms on `--ease-out`; disabled controls and Reduce motion do not move."

## Verification

- **Mechanical**: `npm run build` passes (it runs the contrast check, `tsc --noEmit` and the Vite build).
- **Feel check**: `npm run dev`, open the page, and:
  - Press and hold Advanced's dropdowns, Settings' Done, a preset's Rename, the Test clip icon: each visibly sinks while held and returns on release.
  - Click fast and repeatedly on one button: it never stutters or restarts from full size mid-press (transitions retarget).
  - In Setup (`/?scene=` from `ui/dev-engine.ts` that opens setup), press a microphone row: it sinks slightly, less than a button.
  - The last preset's disabled Delete does not move when pressed.
  - DevTools → Animations panel at 10%: the press goes in quickly and settles, no linear crawl.
  - Turn on Settings → Appearance → Reduce motion: nothing scales.
- **Done when**: all six control types scale on `:active`, disabled ones do not, and Reduce motion disables it.
