import { play } from "../../ui/sound";

const KEY = "hushy.theme";

/** The theme button. The page already has data-theme from the script in <head>. */
export function theme() {
  const root = document.documentElement;
  const button = document.querySelector<HTMLButtonElement>("#theme-toggle");
  if (!button) return;
  const show = () => {
    const next = root.dataset.theme === "light" ? "dark" : "light";
    button.setAttribute("aria-label", `Switch to the ${next} theme`);
    const label = document.querySelector("#theme-label");
    if (label) label.textContent = next === "light" ? "Light" : "Dark";
  };
  show();
  button.addEventListener("click", (event) => {
    play(root.dataset.theme === "light" ? "off" : "on");
    const next = root.dataset.theme === "light" ? "dark" : "light";
    const write = () => {
      root.dataset.theme = next;
      show();
    };
    try {
      localStorage.setItem(KEY, next);
    } catch {
      /* the choice lasts for this visit only */
    }
    const motion = root.dataset.motion !== "reduce" && !matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!motion || !("startViewTransition" in document)) return write();
    // The new theme grows from where the button was pressed (the center of the button, for a key press),
    // as it does in the app (ui/appearance.ts).
    const box = button.getBoundingClientRect();
    const keyboard = event.detail === 0;
    const x = keyboard ? box.left + box.width / 2 : event.clientX;
    const y = keyboard ? box.top + box.height / 2 : event.clientY;
    const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
    const transition = document.startViewTransition(write);
    void transition.ready.then(() =>
      root.animate(
        { clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
        { duration: 700, easing: "cubic-bezier(0.23, 1, 0.32, 1)", pseudoElement: "::view-transition-new(root)" },
      ),
    );
  });
  // Follow the system until the visitor chooses.
  matchMedia("(prefers-color-scheme: light)").addEventListener("change", (event) => {
    try {
      if (localStorage.getItem(KEY)) return;
    } catch {
      /* no choice is kept: follow the system */
    }
    root.dataset.theme = event.matches ? "light" : "dark";
    show();
  });
}
