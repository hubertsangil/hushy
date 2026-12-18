// The motion of a control that jumps to a value (double-click, Delete, Reset).
// The engine gets the new value at once; only the picture travels, so a reset
// never makes the sound wait. A drag never glides: it stays on the pointer.

/** True while Reduce motion is on: things snap instead of travelling. */
export const reduced = () => document.documentElement.dataset.motion === "reduce";

/** Ease-out, as `--ease-out` in app.css: fast at first, then settling. */
const ease = (p: number) => 1 - (1 - p) ** 4;

/** How long a trip takes: 180 ms for a short hop up to 320 ms across the whole range. */
export const duration = (share: number) => Math.round(180 + 140 * Math.min(1, Math.abs(share)));

export interface Glider {
  /** Calls `frame` with 0 to 1 (eased) over `ms`, ending at exactly 1. Replaces a trip in progress. */
  run(ms: number, frame: (progress: number) => void, done?: () => void): void;
  /** Stops where it is, without calling `done`. */
  cancel(): void;
  readonly active: boolean;
}

export function glider(): Glider {
  let id = 0;
  let running = false;
  const cancel = () => {
    cancelAnimationFrame(id);
    running = false;
  };
  return {
    run(ms, frame, done) {
      cancel();
      if (reduced() || ms <= 0) {
        frame(1);
        done?.();
        return;
      }
      running = true;
      const start = performance.now();
      const step = (now: number) => {
        const p = Math.min(1, Math.max(0, (now - start) / ms));
        frame(ease(p));
        if (p < 1) {
          id = requestAnimationFrame(step);
        } else {
          running = false;
          done?.();
        }
      };
      id = requestAnimationFrame(step);
    },
    cancel,
    get active() {
      return running;
    },
  };
}
