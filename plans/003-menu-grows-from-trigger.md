# 003 — Open dropdown menus from their button

- **Status**: DONE (applied 2026-12-18 to the working tree, uncommitted). Correction found in review: two more menus needed their own origin. `.top-bar .menu` (Advanced top bar) opens downward, so it got `transform-origin: top left` and a `@starting-style` of `translateY(-4px) scale(0.97)`; `#send-to .menu` is pinned right, so it got `transform-origin: bottom right`.
- **Commit**: d0c729f
- **Severity**: LOW
- **Category**: Missed opportunities / Physicality & origin
- **Estimated scope**: 1 file (`ui/app.css`), ~25 lines added

## Problem

The device dropdowns open by removing `hidden` (`ui/dropdown.ts:83`) and close by setting it (`ui/dropdown.ts:90`). The menu appears and vanishes in one frame, with nothing tying it to the button that opened it.

```css
/* ui/app.css:1471-1480 — current. Opens upward: the dropdowns sit in the bottom bar. */
.menu {
  position: absolute;
  bottom: calc(100% + var(--space-1));
  left: 0;
  width: 240px;
  padding: var(--space-1);
  border-radius: var(--radius-md);
  background: var(--bg-raised);
}
```

```css
/* ui/app.css:1741-1745 — current. In Settings the menu opens downward. */
.settings .dropdown .menu {
  top: calc(100% + var(--space-1));
  bottom: auto;
  z-index: 1;
}
```

`[hidden]` is `display: none !important` (`ui/app.css:8-10`).

## Target

- **Enter only.** When the menu is shown, it fades in from 97% scale and 4 px toward its button, over 150 ms on `--ease-out`, growing from the corner nearest its button: bottom left in the bottom bar, top left in Settings.
- **Exit stays instant.** Closing is the user moving on (often by picking a row); an instant close is deliberate and avoids fighting `display: none !important`.
- `@starting-style` gives the entry with no JS.
- Reduce motion: opacity only.

```css
/* target — add after the .menu rule (~:1480) */
/* Grows from its button: the bottom bar's menus from the bottom left. Closing
   stays instant. */
.menu {
  transform-origin: bottom left;
  transition:
    opacity 150ms var(--ease-out),
    transform 150ms var(--ease-out);
}

@starting-style {
  .menu {
    opacity: 0;
    transform: translateY(4px) scale(0.97);
  }
}
```

```css
/* target — add after the .settings .dropdown .menu rule (~:1745) */
.settings .dropdown .menu {
  transform-origin: top left;
}

@starting-style {
  .settings .dropdown .menu {
    transform: translateY(-4px) scale(0.97);
  }
}
```

```css
/* target — add to the Reduce motion block at the end of ui/app.css */
:root[data-motion="reduce"] .menu {
  transition: opacity 150ms ease;
}

@starting-style {
  :root[data-motion="reduce"] .menu {
    transform: none;
  }
}
```

## Repo conventions to follow

- Easing token: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` (`ui/app.css:5`).
- Reduce motion is `:root[data-motion="reduce"]`, rules at the end of `ui/app.css`.
- The app runs in Tauri's webview (WebView2/Chromium on Windows, WKWebView on macOS); both support `@starting-style` in current versions.

## Steps

1. In `ui/app.css`, immediately after the existing `.menu { … }` rule, paste the first target block, comment included. Do not edit the existing rule; the new rule adds properties.
2. Immediately after the existing `.settings .dropdown .menu { … }` rule, paste the second target block.
3. Append the third target block to the end of `ui/app.css`.
4. Do not change `ui/dropdown.ts`.

## Boundaries

- Do NOT animate the menu's close.
- Do NOT animate the row highlight (`.menu li.active`): it follows the pointer and arrow keys many times per open.
- Do NOT touch `ui/tray.css` or `ui/dropdown.ts`.
- If `@starting-style` turns out to have no effect in the webview, STOP and report; do not substitute a JS `requestAnimationFrame` toggle.
- Record the choice in `.claude/skills/hushy-design/SKILL.md` under "Choices so far": "A dropdown's menu grows from its button (97% and 4 px, fading in) in 150 ms on `--ease-out`; it closes at once. Reduce motion fades only."

## Verification

- **Mechanical**: `npm run build` passes.
- **Feel check**: `npm run dev`, then:
  - Open the microphone dropdown in the bottom bar: the menu grows up out of the button, from its bottom left corner.
  - Open a dropdown in Settings: it grows downward from its top left corner.
  - Pick a row: the menu disappears at once.
  - Open and close a dropdown repeatedly: every open plays the entry; nothing sticks at partial opacity.
  - Open it with ArrowDown on the focused button: the same entry, short enough not to delay arrow-key navigation.
  - DevTools Animations panel at 10%: scale and fade finish together.
  - Turn on Reduce motion: the menu only fades in.
- **Done when**: both menu directions grow from their buttons, close is instant, and Reduce motion fades only.
