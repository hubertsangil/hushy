import type { Rail } from "./track";

const reduced = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * Each panel's [data-reveal] items rise in, one after another, the first time the panel is in view.
 * They stay shown after that.
 */
export function reveal(rail: Rail) {
  const root = document.documentElement;
  if (reduced()) return;
  root.classList.add("reveal");
  const panels = [...document.querySelectorAll<HTMLElement>(".panel")];
  const shown = new Set<HTMLElement>();

  function show(panel: HTMLElement) {
    if (shown.has(panel)) return;
    shown.add(panel);
    for (const [i, el] of [...panel.querySelectorAll<HTMLElement>("[data-reveal]")].entries()) {
      el.style.setProperty("--i", String(i));
      el.classList.add("in");
      // Once it has landed, its hover and press springs take over from the entrance.
      el.addEventListener("transitionend", (event) => event.target === el && event.propertyName === "transform" && el.classList.add("settled"));
    }
  }

  // Horizontal: the panel the rail settles on. Vertical: a panel that is a third in view.
  rail.onChange((i) => panels[i] && show(panels[i]));
  const watcher = new IntersectionObserver(
    (entries) => {
      if (rail.horizontal) return;
      for (const entry of entries) if (entry.isIntersecting) show(entry.target as HTMLElement);
    },
    { threshold: 0.25 },
  );
  for (const panel of panels) watcher.observe(panel);
  // The first panel is shown on load, after fonts are ready so the type does not jump.
  void document.fonts.ready.then(() => panels[rail.index] && show(panels[rail.index]));
}
