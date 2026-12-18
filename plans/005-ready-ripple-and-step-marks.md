# 005 — Ripple the mesh on "You are ready" and fill the step marks

- **Status**: DONE (applied 2026-12-18 to the working tree, uncommitted). Animations, delays, the no-refill guard and Reduce motion verified in the browser; the overshoot's feel was not judged.
- **Commit**: d0c729f
- **Severity**: LOW
- **Category**: Missed opportunities (delight, first-run)
- **Estimated scope**: 2 files (`ui/app.css`, `ui/setup.ts`), ~40 lines

## Problem

The setup guide's last step, "You are ready", is shown once per install, and is the app's one celebration moment. Its mesh, a clone of the hero mesh, sits there static:

```ts
// ui/setup.ts:66 — current
$("#ready-mesh").append(mesh.cloneNode(true));
```

```css
/* ui/app.css:621-626 — current */
.ready-mesh svg {
  display: block;
  width: 144px;
  height: 144px;
  fill: var(--text-primary);
}
```

The clone keeps the four `<g class="ring">` groups (1, 6, 12, 18 dots; `ui/index.html:56-59`), but the `transform-box`/`transform-origin` that make rings scale from the centre are scoped to `.mesh .ring` (`ui/app.css:292-296`), so they do not apply here.

The step marks above the guide fill instantly, and cannot transition because `show()` rebuilds them with `innerHTML` every time:

```ts
// ui/setup.ts:87 — current
$(".marks").innerHTML = steps.map((_, i) => `<span class="${i <= step ? "reached" : ""}"></span>`).join("");
```

```css
/* ui/app.css:496-505 — current */
.marks span {
  width: 20px;
  height: 4px;
  border-radius: var(--radius-full);
  background: var(--bg-raised);
}

.marks span.reached {
  background: var(--text-primary);
}
```

## Target

1. **Ready ripple** — when the ready step is shown, the rings play the hero's turn-on ripple once: each ring fades from 20% opacity and 90% scale to its resting state over 300 ms on `--ease-out`, delayed 0, 40, 70 and 90 ms from the centre out (the hero's own stagger, `ui/app.css:303-313`). The outer ring alone overshoots to 103% at 70% of its run. It never loops. Because `#step-ready` goes from `display: none` to shown, the animation replays each time that step is shown, which is wanted.
2. **Step marks** — a newly reached mark fills from left to right in 250 ms on `--ease-out`. Marks already reached do not replay.
3. Reduce motion: the ready mesh fades in once over 200 ms with no scale; marks fill at once.

```css
/* target — replaces .ready-mesh svg (ui/app.css:621-626) and adds below it */
.ready-mesh svg {
  display: block;
  width: 144px;
  height: 144px;
  fill: var(--text-primary);
}

/* Shown once at the end of setup: the rings light from the center out, as the
   hero mesh does when it turns on. It does not loop. */
.ready-mesh .ring {
  transform-box: view-box;
  transform-origin: 50% 50%;
  animation: ready-ring 300ms var(--ease-out) both;
}

.ready-mesh .ring:nth-child(2) {
  animation-delay: 40ms;
}

.ready-mesh .ring:nth-child(3) {
  animation-delay: 70ms;
}

.ready-mesh .ring:nth-child(4) {
  animation-name: ready-ring-outer;
  animation-delay: 90ms;
}

@keyframes ready-ring {
  from {
    opacity: 0.2;
    transform: scale(0.9);
  }
}

@keyframes ready-ring-outer {
  from {
    opacity: 0.2;
    transform: scale(0.9);
  }
  70% {
    transform: scale(1.03);
  }
}
```

```css
/* target — add after .marks span.reached (~:505) */
/* The mark just reached fills from the left. */
.marks span.arrived {
  transform-origin: left center;
  animation: mark-fill 250ms var(--ease-out) both;
}

@keyframes mark-fill {
  from {
    transform: scaleX(0);
  }
}
```

```css
/* target — add to the Reduce motion block at the end of ui/app.css */
:root[data-motion="reduce"] .ready-mesh .ring {
  animation: ready-fade 200ms ease both;
}

:root[data-motion="reduce"] .marks span.arrived {
  animation: none;
}

@keyframes ready-fade {
  from {
    opacity: 0;
  }
}
```

```ts
// target — ui/setup.ts, inside setupView's closure (ui/setup.ts:50)
let marked = -1; // the last step whose mark has filled, so a mark fills once

function show() {
  // … unchanged lines …
  $(".marks").innerHTML = steps
    .map((_, i) => {
      const classes = [i <= step ? "reached" : "", i <= step && i > marked && i > 0 ? "arrived" : ""];
      return `<span class="${classes.join(" ").trim()}"></span>`;
    })
    .join("");
  marked = Math.max(marked, step);
  // … unchanged lines …
}
```

Also reset `marked = -1;` inside `open(state, only)` next to `step = 0;`, so a new run of the guide starts fresh.

## Repo conventions to follow

- Easing token: `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)` (`ui/app.css:5`).
- Exemplar for the ripple timing: `ui/app.css:299-313` (`.mesh.lit .ring` 250 ms, delays 40/70/90 ms).
- Reduce motion is `:root[data-motion="reduce"]`, rules at the end of `ui/app.css`.
- `ui/mesh.ts` writes inline `transform`/`opacity` only on the hero mesh's rings, not on the clone. CSS animations override inline styles in any case.

## Steps

1. In `ui/app.css`, replace the `.ready-mesh svg` rule with the first target block (rule unchanged, ring rules and keyframes added after it).
2. In `ui/app.css`, after `.marks span.reached { … }`, paste the second target block.
3. Append the third target block to the end of `ui/app.css`.
4. In `ui/setup.ts`: add `let marked = -1;` next to `let step = 0;` (around `:70`). Replace the `.marks` `innerHTML` line in `show()` (`:87`) with the target code. Add `marked = -1;` in `open()` right after `step = 0;` (around `:240`).
5. Check that `show()` runs only on open and on Back/Continue (`grep -n "show()" ui/setup.ts` → lines ~220, ~233, ~245 at d0c729f). If it is now called on every engine state update, STOP and report: the `marked` guard still prevents replays, but confirm before proceeding.

## Boundaries

- Do NOT animate the hero mesh or change `ui/mesh.ts`.
- Do NOT loop or repeat the ripple on a timer.
- Do NOT add motion to the ready text, the cable name box or the buttons (plan 001 handles button presses).
- Do NOT animate the first mark on open (the `i > 0` guard).
- Record the choice in `.claude/skills/hushy-design/SKILL.md` under "Choices so far": "'You are ready' plays the turn-on ripple once (300 ms, rings 0/40/70/90 ms, outer ring overshoots to 103%); a newly reached step mark fills from the left in 250 ms. Reduce motion fades the mesh in over 200 ms and fills marks at once."

## Verification

- **Mechanical**: `npm run build` passes (includes `tsc --noEmit`).
- **Feel check**: `npm run dev`, open the setup guide (a scene in `ui/dev-engine.ts` with no cable or first start), then:
  - Continue to the next step: only the new mark fills from the left; earlier marks stay still.
  - Go Back, then Continue again: the mark for the revisited step does not refill.
  - Reach "You are ready": the mesh lights from the centre outward and the outer ring gives one slight swell, then everything is still. No further motion while you wait on the screen.
  - DevTools Animations panel at 10%: four staggered ring animations, centre first; the outer ring's overshoot is barely visible at normal speed.
  - Whether the overshoot feels celebratory or cheap cannot be judged from code. If it reads as a wobble, drop the `70%` step from `ready-ring-outer`.
  - Turn on Reduce motion and repeat: the mesh fades in, marks fill at once.
- **Done when**: the ripple plays once per showing, marks fill once per step, and Reduce motion behaves as above.
