// Shows that an action worked: the button's label turns into a check that draws
// itself, and a few dots burst from it. Only called on real success; a failure
// has its own `!` line and a cancelled dialog shows nothing.
import { reduced } from "./glide";
import { play } from "./sound";

const HOLD = 1100;
const CHECK = '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5" pathLength="1"/></svg>';
const timers = new WeakMap<HTMLElement, number>();

let layer: HTMLElement | null = null;
function particles() {
  if (!layer) {
    layer = document.createElement("div");
    layer.className = "particles";
    layer.setAttribute("aria-hidden", "true");
    document.body.append(layer);
  }
  return layer;
}

/** Ten dots flying out from the button's middle, removed once they fade. */
export function burst(button: HTMLElement) {
  const box = button.getBoundingClientRect();
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  const count = 10;
  for (let i = 0; i < count; i++) {
    const angle = ((i + Math.random() * 0.6 - 0.3) / count) * Math.PI * 2;
    // Leave from the button's edge, as an ellipse around it, not from under the label.
    const fromX = (Math.cos(angle) * box.width) / 2;
    const fromY = (Math.sin(angle) * box.height) / 2;
    const reach = 18 + Math.random() * 18;
    const size = 3 + Math.round(Math.random());
    const dot = document.createElement("span");
    dot.className = "particle";
    dot.style.cssText = `left:${x - size / 2}px;top:${y - size / 2}px;width:${size}px;height:${size}px`;
    particles().append(dot);
    const start = `translate(${fromX}px, ${fromY}px) scale(1)`;
    const end = `translate(${fromX + Math.cos(angle) * reach}px, ${fromY + Math.sin(angle) * reach}px) scale(0)`;
    dot
      .animate(
        [
          { transform: start, opacity: 1 },
          { transform: end, opacity: 0 },
        ],
        { duration: 450 + Math.random() * 150, easing: "cubic-bezier(0.23, 1, 0.32, 1)" },
      )
      .finished.finally(() => dot.remove());
  }
}

/** Says `said` to screen readers, unless it is empty. */
export function announce(said: string) {
  const region = document.getElementById("announce");
  if (!region || !said) return;
  // Cleared first, so the same words twice are read twice.
  region.textContent = "";
  requestAnimationFrame(() => (region.textContent = said));
}

/** Takes the check off at once, as when its button is hidden mid-way. */
export function clearSuccess(button: HTMLElement) {
  clearTimeout(timers.get(button));
  button.classList.remove("succeeded");
  button.querySelector(".success-check")?.remove();
}

/** The success feedback on `button`; `sound` is false where the press already sounded. */
export function succeed(button: HTMLElement, said: string, sound = true) {
  clearSuccess(button);
  // Restart the check's animation when it runs again on the same button.
  void button.offsetWidth;
  button.insertAdjacentHTML("beforeend", `<span class="success-check" aria-hidden="true">${CHECK}</span>`);
  button.classList.add("succeeded");
  if (!reduced()) burst(button);
  if (sound) play("confirm");
  announce(said);
  timers.set(
    button,
    window.setTimeout(() => {
      button.classList.remove("succeeded");
      const check = button.querySelector(".success-check");
      // Kept while the label fades back in.
      window.setTimeout(() => check?.remove(), 150);
    }, HOLD),
  );
}
