// The mic mesh's motion. Its four hex rings (1, 6, 12 and 18 dots) answer
// the voice from the center out, and the outer ring shrinks and fades as noise
// cancellation takes noise away. Each ring is a spring, stepped by one
// animation frame loop that stops once every spring is at rest, so a quiet room
// draws nothing. The springs only get new targets from the 30 Hz meter reading.

/** What the mesh is doing; the colors and the slash come from CSS. */
export type MeshMode = "lit" | "still" | "apart";

interface Spring {
  x: number;
  v: number;
  to: number;
}

interface Ring {
  el: SVGGElement;
  scale: Spring;
  opacity: Spring;
  /** Stiffness: the center answers first and the outer rings trail it. */
  k: number;
  /** When the ring gets its share of the turn-on ripple, if it is waiting. */
  kickAt: number;
  written: string;
}

const STIFFNESS = [420, 340, 280, 220];
/** Below 1, so a ring overshoots a little: the playful part. */
const DAMPING = 0.72;
/** How much each ring swells at full voice. */
const SWELL = [0.14, 0.09, 0.05, 0.02];
/** How much the outer ring shrinks at full noise removal. */
const NOISE_SHRINK = 0.1;
/** How much of each new noise reading counts, at 30 readings a second. */
const NOISE_SMOOTHING = 0.15;
/** How much each ring drifts out while the audio cannot run. */
const APART = [0, 0.04, 0.05, 0.06];
/** When each ring's turn-on ripple starts, in ms, and how hard it pushes. */
const RIPPLE_MS = [0, 40, 70, 90];
const RIPPLE = 1.1;
/** Target changes smaller than these are left alone, so a steady room stays still. */
const SCALE_STEP = 0.006;
const OPACITY_STEP = 0.02;
const REST = 0.0008;

const clamp = (value: number) => Math.min(1, Math.max(0, value));
const spring = (x: number): Spring => ({ x, v: 0, to: x });

export interface MeshMotion {
  /** Sets what the mesh is doing. */
  mode(mode: MeshMode): void;
  /** The input level in dB and how much noise was removed, in dB. */
  level(inputDb: number, removedDb: number): void;
}

/** Moves the rings in `dots`. While `reduced()` is true the rings stay still and bright. */
export function meshMotion(dots: SVGSVGElement, reduced: () => boolean): MeshMotion {
  const rings: Ring[] = [...dots.querySelectorAll<SVGGElement>(".ring")].map((el, i) => ({
    el,
    scale: spring(1),
    opacity: spring(1),
    k: STIFFNESS[i],
    kickAt: 0,
    written: "",
  }));
  let mode: MeshMode | null = null;
  let voice = 0;
  let noise = 0;
  let frame = 0;
  let last = 0;

  const retarget = (s: Spring, to: number, step: number) => {
    if (Math.abs(to - s.to) < step) return false;
    s.to = to;
    return true;
  };

  /** Points every spring at where the mode and levels put it. */
  function aim() {
    const still = reduced();
    let moved = false;
    for (const [i, ring] of rings.entries()) {
      let scale = 1;
      let opacity = 1;
      if (mode === "lit" && !still) {
        const glow = 0.45 + 0.55 * voice;
        const outer = i === rings.length - 1;
        scale = 1 + SWELL[i] * voice - (outer ? NOISE_SHRINK * noise : 0);
        opacity = outer ? glow * (1 - 0.5 * noise) : glow;
      } else if (mode === "apart" && !still) {
        scale = 1 + APART[i];
      }
      // Snap rather than ease when motion is reduced.
      if (still) {
        ring.scale = spring(scale);
        ring.opacity = spring(opacity);
        ring.kickAt = 0;
        moved = write(ring) || moved;
        continue;
      }
      moved = retarget(ring.scale, scale, SCALE_STEP) || moved;
      moved = retarget(ring.opacity, opacity, OPACITY_STEP) || moved;
    }
    if (moved) wake();
  }

  function write(ring: Ring) {
    const transform = `scale(${ring.scale.x.toFixed(4)})`;
    const opacity = clamp(ring.opacity.x).toFixed(3);
    const written = `${transform} ${opacity}`;
    if (written === ring.written) return false;
    ring.written = written;
    ring.el.style.transform = transform;
    ring.el.style.opacity = opacity;
    return true;
  }

  function wake() {
    if (frame) return;
    last = performance.now();
    frame = requestAnimationFrame(step);
  }

  /** Semi-implicit Euler; true while the spring still moves. */
  function advance(s: Spring, k: number, dt: number) {
    const c = 2 * DAMPING * Math.sqrt(k);
    s.v += (k * (s.to - s.x) - c * s.v) * dt;
    s.x += s.v * dt;
    if (Math.abs(s.to - s.x) < REST && Math.abs(s.v) < REST * 10) {
      s.x = s.to;
      s.v = 0;
      return false;
    }
    return true;
  }

  function step(now: number) {
    // A frame after the window was hidden must not throw the springs.
    const dt = Math.min(1 / 30, (now - last) / 1000);
    last = now;
    let moving = false;
    for (const ring of rings) {
      if (ring.kickAt) {
        if (now >= ring.kickAt) {
          ring.scale.v += RIPPLE;
          ring.kickAt = 0;
        }
        moving = true;
      }
      moving = advance(ring.scale, ring.k, dt) || moving;
      moving = advance(ring.opacity, ring.k, dt) || moving;
      write(ring);
    }
    frame = moving ? requestAnimationFrame(step) : 0;
  }

  return {
    mode(next) {
      if (next === mode) return;
      // A ripple from the center out when noise cancelling turns on, not at start.
      if (next === "lit" && mode !== null && !reduced()) {
        const now = performance.now();
        for (const [i, ring] of rings.entries()) ring.kickAt = now + RIPPLE_MS[i];
        wake();
      }
      mode = next;
      aim();
    },
    level(inputDb, removedDb) {
      // Dim in silence, full from -18 dB up; noise counts fully from 24 dB removed.
      voice = clamp((inputDb + 60) / 42);
      // Removal is the most of any 10 ms, so it jumps; smoothed, a steady fan
      // settles the outer ring instead of keeping it twitching.
      noise += (clamp(removedDb / 24) - noise) * NOISE_SMOOTHING;
      aim();
    },
  };
}
