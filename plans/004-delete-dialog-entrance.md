# 004 — Fade and scale the delete dialog in and out

- **Status**: DONE (applied 2026-12-18 to the working tree, uncommitted). Entry verified in the browser; the exit keeps `display`/`overlay` for 150 ms, but the fade itself was not watched.
- **Commit**: d0c729f
- **Severity**: LOW
- **Category**: Missed opportunities
- **Estimated scope**: 1 file (`ui/app.css`), ~35 lines added

## Problem

Deleting a preset opens `#delete-dialog` with `dialog.showModal()` (`ui/presets.ts:135`). The dialog and its 70% backdrop appear in a single frame, and close the same way.

```css
/* ui/app.css:1747-1762 — current */
/* Asks before something that cannot be undone. */
.dialog {
  width: 360px;
  margin: auto;
  padding: var(--space-5);
  border: 0;
  border-radius: var(--radius-lg);
  background: var(--bg-raised);
  color: var(--text-primary);
}

.dialog::backdrop {
  border-radius: var(--radius-lg);
  background: var(--bg-canvas);
  opacity: 0.7;
}
```

Markup: `ui/index.html:308` (`<dialog id="delete-dialog" class="dialog" …>`).

## Target

- **Enter**: the dialog fades in from 96% scale, centred (modals keep a centre origin), 200 ms on `--ease-out`. The backdrop fades from 0 to 0.7 over the same 200 ms.
- **Exit**: faster, 150 ms, the same way back (fade to 0, scale to 96%). `overlay` and `display` transition with `allow-discrete` so the dialog stays in the top layer until the fade finishes.
- Reduce motion: fade only, no scale.

```css
/* target — add after the .dialog::backdrop rule (~:1762) */
/* Fades in from 96%, centred, and leaves faster than it came. */
.dialog {
  opacity: 0;
  transform: scale(0.96);
  transition:
    opacity 150ms var(--ease-out),
    transform 150ms var(--ease-out),
    overlay 150ms allow-discrete,
    display 150ms allow-discrete;
}

.dialog[open] {
  opacity: 1;
  transform: none;
  transition-duration: 200ms;
}

@starting-style {
  .dialog[open] {
    opacity: 0;
    transform: scale(0.96);
  }
}

.dialog::backdrop {
  opacity: 0;
  transition:
    opacity 150ms var(--ease-out),
    overlay 150ms allow-discrete,
    display 150ms allow-discrete;
}

.dialog[open]::backdrop {
  opacity: 0.7;
  transition-duration: 200ms;
}

@starting-style {
  .dialog[open]::backdrop {
    opacity: 0;
  }
}
```

```css
/* target — add to the Reduce motion block at the end of ui/app.css */
:root[data-motion="reduce"] .dialog,
:root[data-motion="reduce"] .dialog[open] {
  transform: none;
}

@starting-style {
  :root[data-motion="reduce"] .dialog[open] {
    transform: none;
  }
}
```

## Repo conventions to follow

- Easing token: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` (`ui/app.css:5`).
- Asymmetric timing is already the house style: the mesh turns on in 250 ms and off in 150 ms (`ui/app.css:292-301`). The dialog follows it: 200 ms in, 150 ms out.
- Reduce motion is `:root[data-motion="reduce"]`, rules at the end of `ui/app.css`.

## Steps

1. In `ui/app.css`, after the existing `.dialog::backdrop { … }` rule, paste the first target block. Leave the existing `.dialog` and `.dialog::backdrop` rules in place. The new `opacity: 0` on `.dialog::backdrop` intentionally overrides the existing `opacity: 0.7`, which moves to `.dialog[open]::backdrop`.
2. Append the second target block to the end of `ui/app.css`.
3. Do not change `ui/presets.ts`; `showModal()` and the `close` event stay as they are. The `close` listener (`ui/presets.ts:138`) fires immediately on close, not after the fade, which is fine.

## Boundaries

- Do NOT move the dialog off-centre or give it a trigger origin.
- Do NOT change dialog markup, focus (`autofocus` on Cancel) or the form.
- Do NOT add JS to delay closing.
- If the exit fade does not play (dialog vanishes at once) but the entry works, accept that and note it in the plan's Status line; do not add JS to fix it.
- Record the choice in `.claude/skills/hushy-design/SKILL.md` under "Choices so far": "The delete dialog fades in from 96% in 200 ms on `--ease-out` with its backdrop, and leaves in 150 ms. Reduce motion fades only."

## Verification

- **Mechanical**: `npm run build` passes.
- **Feel check**: `npm run dev` → Settings → Presets (keep at least two presets) → Delete:
  - The dialog grows slightly into place from its centre while the backdrop dims in.
  - Cancel (button, Esc, and Enter on the focused Cancel): it shrinks back and fades out, noticeably quicker than it came.
  - Focus lands on Cancel as soon as it opens; typing Esc mid-entry closes it smoothly from where it is.
  - DevTools Animations panel at 10%: the backdrop and the dialog move together.
  - Turn on Reduce motion: both only fade.
- **Done when**: entry and exit both play (or the exit limitation is noted), timings are 200/150 ms, and Reduce motion removes the scale.
