import { play } from "../../ui/sound";
import { load } from "./lotties";
import type { Rail } from "./track";

const STEP_MS = 2000;
/** Each step owns 60 of the drawing's 180 frames. */
const FRAMES = 60;
const reduced = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * "Set up one time": three steps that advance on their own while the panel is in view.
 * A click picks a step. The drawing shows the steps as the signal's path from the mic to the apps.
 */
export function how(rail: Rail) {
  const root = document.querySelector<HTMLElement>("[data-how]");
  const stage = root?.querySelector<HTMLElement>("[data-lottie-how]");
  if (!root || !stage) return;
  const steps = [...root.querySelectorAll<HTMLButtonElement>(".step")];
  const item = load(stage, "how", false);
  root.style.setProperty("--step-ms", `${STEP_MS}ms`);
  let current = -1;
  let timer = 0;
  let visible = false;
  let loaded = false;
  item.addEventListener("DOMLoaded", () => {
    loaded = true;
    show(current < 0 ? 0 : current, false);
  });

  function show(next: number, animate = true) {
    window.clearTimeout(timer);
    current = next;
    for (const [i, step] of steps.entries()) {
      step.toggleAttribute("data-done", i < next);
      // Restart the bar's animation: remove the mark, force a layout, then set it.
      step.removeAttribute("aria-current");
      if (i === next) {
        void step.offsetWidth;
        step.setAttribute("aria-current", "true");
      }
    }
    if (loaded) {
      const from = next * FRAMES;
      if (reduced() || !animate) item.goToAndStop(from + FRAMES - 1, true);
      else item.playSegments([from, from + FRAMES], true);
    }
    if (visible && !reduced()) timer = window.setTimeout(() => show((next + 1) % steps.length), STEP_MS);
  }

  for (const [i, step] of steps.entries()) {
    step.dataset.sound = "off";
    step.addEventListener("click", () => {
      play("step");
      show(i);
    });
  }

  new IntersectionObserver(
    ([entry]) => {
      visible = entry.isIntersecting;
      if (visible) show(0); // start over each time the panel comes into view
      else window.clearTimeout(timer);
    },
    { threshold: 0.6 },
  ).observe(root);

  show(0, false);
  void rail;
}
