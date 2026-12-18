# Animation plans

Written against commit `d0c729f` (branch `themes-accessibility`). Each plan is self-contained: hand one file to any agent, or run `improve-animations execute plans/NNN-….md`.

| # | Plan | Severity | Files | Status |
| --- | --- | --- | --- | --- |
| 001 | [Press feedback on every pressable control](001-press-feedback.md) | MEDIUM | `ui/app.css` | DONE |
| 002 | [Slide the switch thumb, stretch it while pressed](002-toggle-slide-and-stretch.md) | MEDIUM | `ui/app.css` | DONE |
| 003 | [Open dropdown menus from their button](003-menu-grows-from-trigger.md) | LOW | `ui/app.css` | DONE |
| 004 | [Fade and scale the delete dialog](004-delete-dialog-entrance.md) | LOW | `ui/app.css` | DONE |
| 005 | [Ready ripple and step marks](005-ready-ripple-and-step-marks.md) | LOW | `ui/app.css`, `ui/setup.ts` | DONE |
| 006 | [Sliding pill in two-option switchers](006-segmented-sliding-indicator.md) | LOW | `ui/app.css` | DONE |

## Recommended order

1. **001**: highest leverage: one rule, felt on every click.
2. **002**: the most-touched control in Advanced and Settings.
3. **006**, **003**, **004**: continuity, in any order.
4. **005**: first-run only; do it last and judge the overshoot by eye.

## Dependencies and conflicts

- No plan needs another's result, but **all six append to the Reduce motion block at the end of `ui/app.css`**, and 001/002/006 edit nearby rules. Run them one after another, not in parallel, or expect merge conflicts in that block.
- 001 deliberately excludes `.toggle` (002) and segmented buttons (006), so they never stack two transforms.
- Every plan adds one line to "Choices so far" in `.claude/skills/hushy-design/SKILL.md`, as that skill requires.

## Shared facts (repeated inside each plan)

- Only easing token: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` (`ui/app.css:5`).
- Reduce motion is the app setting `:root[data-motion="reduce"]`, not `prefers-reduced-motion`.
- Check: `npm run build` (contrast check, `tsc --noEmit`, Vite build). Feel-check with `npm run dev` and the scenes in `ui/dev-engine.ts`.
