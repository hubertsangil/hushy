// How the window and the tray popup look: the theme, high contrast and reduce
// motion. The engine remembers them; this shows them, and the Appearance page
// of Settings changes them (screens/settings-appearance.png).

export type Theme = "dark" | "light" | "system";

/** Mirrors the engine's `Appearance`. */
export interface Appearance {
  theme: Theme;
  high_contrast: boolean;
  reduce_motion: boolean;
}

export type AppearanceCommand =
  | { type: "set_theme"; value: Theme }
  | { type: "set_high_contrast" | "set_reduce_motion"; value: boolean };

/** Kept by the window, so its first paint already has the right theme. */
const REMEMBERED = "hushy-appearance";
const systemDark = matchMedia("(prefers-color-scheme: dark)");
let shown: Appearance | null = null;

/** Where a theme change was asked for, so the new theme can grow from there. */
let revealFrom: { x: number; y: number; at: number } | null = null;
/** The engine answers in a moment; an older ask was not the cause of a change. */
const REVEAL_WINDOW_MS = 1000;
const REVEAL_MS = 400;
const EASE_OUT = "cubic-bezier(0.23, 1, 0.32, 1)"; // --ease-out

/** Puts the appearance on the page: `data-theme`, `data-contrast`, `data-motion`. */
export function applyAppearance(appearance: Appearance) {
  shown = appearance;
  const root = document.documentElement;
  const theme = appearance.theme === "system" ? (systemDark.matches ? "dark" : "light") : appearance.theme;
  const write = () => {
    root.dataset.theme = theme;
    if (appearance.high_contrast) root.dataset.contrast = "more";
    else delete root.dataset.contrast;
    if (appearance.reduce_motion) root.dataset.motion = "reduce";
    else delete root.dataset.motion;
  };
  const from = revealFrom && performance.now() - revealFrom.at < REVEAL_WINDOW_MS ? revealFrom : null;
  if (theme !== root.dataset.theme) revealFrom = null;
  if (from && theme !== root.dataset.theme && "startViewTransition" in document) {
    const transition = document.startViewTransition(write);
    // Reduce motion keeps the crossfade from the CSS and draws no circle.
    if (!appearance.reduce_motion) {
      const { x, y } = from;
      const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
      void transition.ready.then(() =>
        root.animate(
          { clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
          { duration: REVEAL_MS, easing: EASE_OUT, pseudoElement: "::view-transition-new(root)" },
        ),
      );
    }
  } else {
    write();
  }
  try {
    localStorage.setItem(REMEMBERED, JSON.stringify(appearance));
  } catch {
    // Only the first paint of the next start depends on it.
  }
}

// System follows the computer also when it changes while Hushy runs.
systemDark.addEventListener("change", () => {
  if (shown?.theme === "system") applyAppearance(shown);
});

// The last appearance shown, until the engine's arrives.
try {
  const remembered = localStorage.getItem(REMEMBERED);
  if (remembered) applyAppearance(JSON.parse(remembered) as Appearance);
} catch {
  // Dark, as the page starts.
}

function reveal(point: { x: number; y: number }) {
  revealFrom = { ...point, at: performance.now() };
}

function centerOf(el: HTMLElement) {
  const box = el.getBoundingClientRect();
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
}

const THEMES: [Theme, string][] = [
  ["dark", "Dark"],
  ["light", "Light"],
  ["system", "System"],
];

/** A small drawing of the window in each theme, in that theme's own colors. */
const PREVIEWS: Record<Theme, string> = {
  dark: `<rect class="pv-dark-bg" width="96" height="72" rx="4"/>
    <rect class="pv-dark-block" x="8" y="8" width="80" height="36" rx="4"/>
    <rect class="pv-dark-pill" x="8" y="52" width="36" height="12" rx="4"/>`,
  light: `<rect class="pv-light-bg" width="96" height="72" rx="4"/>
    <rect class="pv-light-block" x="8" y="8" width="80" height="36" rx="4"/>
    <rect class="pv-light-pill" x="8" y="52" width="36" height="12" rx="4"/>`,
  system: `<rect class="pv-light-bg" width="96" height="72" rx="4"/>
    <path class="pv-dark-bg" d="M4 0H48V72H4A4 4 0 0 1 0 68V4A4 4 0 0 1 4 0Z"/>
    <rect class="pv-dark-block" x="8" y="8" width="80" height="36" rx="4"/>
    <rect class="pv-dark-pill" x="8" y="52" width="36" height="12" rx="4"/>
    <rect class="pv-light-block" x="52" y="52" width="36" height="12" rx="4"/>`,
};

/**
 * The Appearance page: Theme tiles (a radio group: arrow keys move and choose),
 * and the High contrast and Reduce motion toggles. Returns the function that
 * shows the engine's appearance.
 */
export function appearancePage(root: HTMLElement, send: (command: AppearanceCommand) => void) {
  const tiles = root.querySelector<HTMLElement>(".theme-tiles")!;
  const buttons = THEMES.map(([theme, name]) => {
    const tile = document.createElement("button");
    tile.type = "button";
    tile.className = "theme-tile";
    tile.setAttribute("role", "radio");
    tile.dataset.theme = theme;
    tile.innerHTML = `
      <svg class="theme-preview" viewBox="0 0 96 72" aria-hidden="true">${PREVIEWS[theme]}
        <rect class="pv-frame" x="0.5" y="0.5" width="95" height="71" rx="3.5"/></svg>
      <span class="type-label"><span class="theme-check" aria-hidden="true">✓ </span>${name}</span>`;
    tile.addEventListener("click", (event) => {
      // A key press clicks at 0, 0: grow from the tile instead.
      const keyboard = event.clientX === 0 && event.clientY === 0;
      reveal(keyboard ? centerOf(tile) : { x: event.clientX, y: event.clientY });
      send({ type: "set_theme", value: theme });
    });
    return tile;
  });
  tiles.replaceChildren(...buttons);
  tiles.addEventListener("keydown", (event) => {
    const at = buttons.findIndex((b) => b === document.activeElement);
    const moves: Record<string, number> = {
      ArrowRight: at + 1,
      ArrowDown: at + 1,
      ArrowLeft: at - 1,
      ArrowUp: at - 1,
      Home: 0,
      End: buttons.length - 1,
    };
    if (at < 0 || !(event.key in moves)) return;
    event.preventDefault();
    const next = buttons[(moves[event.key] + buttons.length) % buttons.length];
    next.focus();
    reveal(centerOf(next));
    send({ type: "set_theme", value: next.dataset.theme as Theme });
  });

  const contrast = root.querySelector<HTMLElement>("#high-contrast")!;
  const motion = root.querySelector<HTMLElement>("#reduce-motion")!;
  let current: Appearance | null = null;
  contrast.addEventListener("click", () => {
    if (current) send({ type: "set_high_contrast", value: !current.high_contrast });
  });
  motion.addEventListener("click", () => {
    if (current) send({ type: "set_reduce_motion", value: !current.reduce_motion });
  });

  return (appearance: Appearance) => {
    current = appearance;
    for (const tile of buttons) {
      const on = tile.dataset.theme === appearance.theme;
      tile.setAttribute("aria-checked", String(on));
      // One stop in the Tab order, on the theme chosen.
      tile.tabIndex = on ? 0 : -1;
    }
    contrast.setAttribute("aria-checked", String(appearance.high_contrast));
    motion.setAttribute("aria-checked", String(appearance.reduce_motion));
  };
}
