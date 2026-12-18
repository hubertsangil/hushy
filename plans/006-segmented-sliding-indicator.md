# 006 — Slide the selection in two-option segmented controls

- **Status**: DONE (applied 2026-12-18 to the working tree, uncommitted). Correction found in review: `.clip-versions` also needs `left: auto;`, or the inherited `.segmented { left: 50% }` shifts it half the window right once it is `position: relative`.
- **Commit**: d0c729f
- **Severity**: LOW
- **Category**: Missed opportunities / State indication
- **Estimated scope**: 1 file (`ui/app.css`), ~50 lines

## Problem

The two-option switchers (Simple/Advanced and General/Appearance in the title bar, Raw/Processed in the Test view, Pad/Fine tune in the Voice panel) paint the pressed button's own background, so the selection jumps from one side to the other.

```css
/* ui/app.css:779-801 — current */
.segmented {
  position: absolute;
  left: 50%;
  display: flex;
  width: 200px;
  height: 32px;
  padding: 2px;
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  transform: translateX(-50%);
}

.segmented button {
  flex: 1;
  border-radius: 6px;
  color: var(--text-secondary);
  text-align: center;
}

.segmented button[aria-pressed="true"] {
  background: var(--action-bg);
  color: var(--action-text);
}
```

```css
/* ui/app.css:717-723 — current */
.segmented.clip-versions {
  position: static;
  width: 248px;
  height: var(--size-control-md);
  margin-top: var(--space-5);
  transform: none;
}
```

```css
/* ui/app.css:977-996 — current */
.eq-views {
  display: flex;
  height: 28px;
  margin-left: var(--space-3);
  padding: 2px;
  border-radius: var(--radius-md);
  background: var(--bg-canvas);
}

.eq-views button {
  width: 82px;
  border-radius: 6px;
  color: var(--text-secondary);
  text-align: center;
}

.eq-views button[aria-pressed="true"] {
  background: var(--action-bg);
  color: var(--action-text);
}
```

Markup: `ui/index.html:19-26` (`#views`, `#settings-pages`), `ui/index.html:211-214` (`.clip-versions`), `ui/eq.ts:88-91` (`.eq-views`). Every one of these groups has exactly two buttons. `aria-pressed` is set by `ui/main.ts:510-511`, `:559-560`, `ui/clip.ts:117-118`, `ui/eq.ts:321`.

## Target

Pure CSS, no markup or TypeScript changes. Each group gets one `::before` pill, half its inner width, that sits under the first button and slides under the second with `translateX(100%)` when the second is pressed (`:has()`). The slide is 200 ms on `--ease-out`, as a transition so fast clicks retarget. Buttons keep only their text colour, which fades in 150 ms. Reduce motion: the pill moves at once and only the text colour fades.

```css
/* target — replaces the .segmented button rules (ui/app.css:791-801) */
/* Two options with one pill under them, which slides to the pressed one. */
.segmented button {
  position: relative;
  z-index: 1;
  flex: 1;
  border-radius: 6px;
  color: var(--text-secondary);
  text-align: center;
  transition: color 150ms ease;
}

.segmented button[aria-pressed="true"] {
  color: var(--action-text);
}

:is(.segmented, .eq-views)::before {
  content: "";
  position: absolute;
  top: 2px;
  bottom: 2px;
  left: 2px;
  width: calc(50% - 2px);
  border-radius: 6px;
  background: var(--action-bg);
  transition: transform 200ms var(--ease-out);
}

:is(.segmented, .eq-views):has(> button:nth-child(2)[aria-pressed="true"])::before {
  transform: translateX(100%);
}

/* No pill until one option is pressed (the Voice view sets it after it draws). */
:is(.segmented, .eq-views):not(:has(> button[aria-pressed="true"]))::before {
  opacity: 0;
}
```

```css
/* target — .segmented.clip-versions (ui/app.css:717): position static → relative */
.segmented.clip-versions {
  position: relative; /* anchors its pill; left: auto keeps it in place */
  left: auto;
  width: 248px;
  height: var(--size-control-md);
  margin-top: var(--space-5);
  transform: none;
}
```

```css
/* target — replaces the .eq-views button rules (ui/app.css:986-996) and adds
   position: relative to .eq-views */
.eq-views {
  position: relative;
  display: flex;
  height: 28px;
  margin-left: var(--space-3);
  padding: 2px;
  border-radius: var(--radius-md);
  background: var(--bg-canvas);
}

.eq-views button {
  position: relative;
  z-index: 1;
  width: 82px;
  border-radius: 6px;
  color: var(--text-secondary);
  text-align: center;
  transition: color 150ms ease;
}

.eq-views button[aria-pressed="true"] {
  color: var(--action-text);
}
```

```css
/* target — add to the Reduce motion block at the end of ui/app.css */
:root[data-motion="reduce"] :is(.segmented, .eq-views)::before {
  transition: none;
}
```

## Repo conventions to follow

- Easing token: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` (`ui/app.css:5`). Colour fades use plain `ease` 150 ms, e.g. `ui/app.css:296`.
- `.segmented` is already `position: absolute` (`ui/app.css:780`), so the pill anchors to it with no change; only `.clip-versions` (static) and `.eq-views` (unpositioned) need `position: relative`.
- High contrast outlines `.segmented` and `.eq-views` (`ui/app.css:~1920-1940`); the outline is on the container, so it is unaffected.

## Steps

1. Replace the two `.segmented button` rules (`ui/app.css:791-801`) with the first target block.
2. In `.segmented.clip-versions` (`ui/app.css:717`), change `position: static;` to `position: relative;`. Nothing else in that rule changes.
3. Replace `.eq-views`, `.eq-views button`, `.eq-views button[aria-pressed="true"]` (`ui/app.css:977-996`) with the third target block.
4. Append the fourth target block to the end of `ui/app.css`.
5. Confirm each group has exactly two buttons: `ui/index.html` (`#views`, `#settings-pages`, `.clip-versions`) and `ui/eq.ts` (`.eq-views`). If any has three or more, STOP and report: this plan only handles two.

## Boundaries

- Do NOT touch `.eq-kinds` (more than two options; it keeps the per-button fill).
- Do NOT change markup or TypeScript.
- Do NOT add press scale to these buttons.
- Do NOT touch `ui/tray.css`.
- Record the choice in `.claude/skills/hushy-design/SKILL.md` under "Choices so far": "Two-option switchers have one pill that slides to the pressed option in 200 ms on `--ease-out`; the labels' colour fades in 150 ms. Reduce motion moves the pill at once."

## Verification

- **Mechanical**: `npm run build` passes (the contrast check covers the colours, which are unchanged).
- **Feel check**: `npm run dev`, then:
  - Click Advanced, then Simple: the pill slides across and the label colours swap as it passes. The view itself still switches instantly (by design).
  - Open Settings: General/Appearance slides the same way.
  - Test view: Raw/Processed slides; the control sits where it did before (no layout shift from `position: relative`).
  - Advanced → Voice panel: Pad/Fine tune slides; check on first load the pill is under the right option, not briefly under the left.
  - Click back and forth rapidly: the pill reverses mid-slide from where it is.
  - Light theme (`/?theme=light`) and High contrast: the pill keeps its `--action-bg` colour and the text stays readable over it.
  - Turn on Reduce motion: the pill jumps; labels still fade.
- **Done when**: all four groups slide, no pressed-button background remains on them, and Reduce motion moves the pill at once.
