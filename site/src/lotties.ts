import lottie, { type AnimationItem } from "lottie-web/build/player/lottie_light";

const reduced = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Loads one drawing. The files are in white; site.css draws them in the theme's text color. */
export function load(container: HTMLElement, name: string, loop = true, fit: "slice" | "meet" = "slice"): AnimationItem {
  return lottie.loadAnimation({
    container,
    renderer: "svg",
    loop,
    autoplay: false,
    path: `${import.meta.env.BASE_URL}lottie/${name}.json`,
    rendererSettings: { preserveAspectRatio: `xMidYMid ${fit}`, progressiveLoad: true },
  });
}

/** The feature drawings play while they are in view. With reduced motion, each shows one still frame. */
export function lotties() {
  const stages = [...document.querySelectorAll<HTMLElement>("[data-lottie]")];
  const items = new Map<Element, AnimationItem>();
  const still = reduced();
  const watcher = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const item = items.get(entry.target);
        if (!item) continue;
        if (entry.isIntersecting) item.play();
        else item.pause();
      }
    },
    { threshold: 0.4 },
  );
  for (const stage of stages) {
    const item = load(stage, stage.dataset.lottie!, true, "meet");
    items.set(stage, item);
    if (still) item.addEventListener("DOMLoaded", () => item.goToAndStop(Number(stage.dataset.poster ?? 0), true));
    else watcher.observe(stage);
  }
}
