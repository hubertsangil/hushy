import { duration, glider } from "./glide";
import { play, scrubber } from "./sound";

export interface FaderOptions {
  name: string;
  /** Read out in place of `name`, where that alone says too little. */
  label: string;
  min: number;
  max: number;
  /** What an arrow key or a notch of the wheel adds; `fine` is used with Shift. */
  step: number;
  fine: number;
  initial: number;
  format: (value: number) => string;
  change: (value: number) => void;
  /** Marks the value the fader starts from, with its label. */
  tick?: string;
}

/**
 * A vertical fader with its value below, built inside `root`. Drag it, scroll
 * over it, use the keys, double-click to restore the default, or click the
 * value to type one. The returned function shows the engine's value.
 */
export function fader(root: HTMLElement, options: FaderOptions) {
  const { name, label, min, max, step, fine, initial, format, change, tick } = options;
  const share = (value: number) => (value - min) / (max - min);
  root.classList.add("fader");
  root.innerHTML = `
    <span class="fader-name type-caption" aria-hidden="true">${name}</span>
    <div class="fader-track" role="slider" tabindex="0" aria-label="${label}" aria-orientation="vertical"
         aria-valuemin="${min}" aria-valuemax="${max}">
      <div class="fader-fill"></div>
      <div class="fader-thumb"></div>
    </div>
    ${tick ? `<span class="fader-tick type-caption" aria-hidden="true">${tick}</span>` : ""}
    <button type="button" class="fader-value type-label"></button>
    <input class="fader-input type-label" inputmode="decimal" aria-label="${label}" hidden />`;
  const track = root.querySelector<HTMLElement>(".fader-track")!;
  const fill = root.querySelector<HTMLElement>(".fader-fill")!;
  const thumb = root.querySelector<HTMLElement>(".fader-thumb")!;
  const text = root.querySelector<HTMLButtonElement>(".fader-value")!;
  const input = root.querySelector("input")!;
  root.querySelector<HTMLElement>(".fader-tick")?.style.setProperty("--at", String(share(initial)));

  let value = initial;
  /** What is drawn: the same, except while a reset glides to the default. */
  let shown = initial;
  const glide = glider();
  let off = false;
  /** Where a drag last was, while one is going on. */
  let drag: number | null = null;

  function draw() {
    const at = share(shown);
    fill.style.height = `${at * 100}%`;
    thumb.style.setProperty("--at", String(at));
    text.textContent = off ? "Off" : format(Math.round(shown * 10) / 10);
    text.setAttribute("aria-label", `${label}: ${text.textContent}. Type a value`);
    track.setAttribute("aria-valuenow", String(value));
    track.setAttribute("aria-valuetext", text.textContent!);
    root.classList.toggle("off", off);
  }

  const scrub = scrubber();
  /** What a change sounds like: a soft scratch along the range, a tick through the default, a knock at an end. */
  function cue(before: number, now: number, travel: boolean) {
    if (travel) return play("reset");
    if ((before < initial && now >= initial) || (before > initial && now <= initial)) return play("detent");
    if ((now === min || now === max) && before !== now) return play("edge");
    scrub((now - min) / (max - min));
  }

  function set(next: number, travel = false) {
    const clamped = Math.round(Math.min(max, Math.max(min, next)) * 10) / 10;
    if (clamped === value) return;
    const from = shown;
    cue(value, clamped, travel);
    value = clamped;
    if (travel) {
      // The engine has the value now; the thumb and the number follow.
      glide.run(duration((value - from) / (max - min)), (p) => {
        shown = from + (value - from) * p;
        draw();
      });
    } else {
      glide.cancel();
      shown = value;
      draw();
    }
    change(value);
  }

  const at = (y: number) => {
    const { bottom, height } = track.getBoundingClientRect();
    return min + ((bottom - y) / height) * (max - min);
  };
  const snap = (next: number, to: number) => Math.round(next / to) * to;

  track.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    // A press takes over from a reset still on its way.
    glide.cancel();
    shown = value;
    track.setPointerCapture(event.pointerId);
    track.classList.add("pointing");
    track.focus();
    play("grab");
    drag = event.clientY;
    if (!event.shiftKey && event.target !== thumb) set(snap(at(event.clientY), step));
  });
  track.addEventListener("pointermove", (event) => {
    if (drag === null) return;
    // Shift moves a fifth as far as the pointer does.
    if (event.shiftKey) set(value + ((at(event.clientY) - at(drag)) / 5));
    else set(snap(at(event.clientY), step));
    drag = event.clientY;
  });
  track.addEventListener("lostpointercapture", () => (drag = null));
  track.addEventListener("dblclick", () => set(initial, true));
  root.addEventListener("wheel", (event) => {
    event.preventDefault();
    set(value - Math.sign(event.deltaY || event.deltaX) * (event.shiftKey ? fine : step));
  });
  track.addEventListener("keydown", (event) => {
    track.classList.remove("pointing");
    const by = event.shiftKey ? fine : step;
    const moves: Record<string, number> = {
      ArrowUp: value + by,
      ArrowRight: value + by,
      ArrowDown: value - by,
      ArrowLeft: value - by,
      PageUp: value + step * 10,
      PageDown: value - step * 10,
      Home: min,
      End: max,
    };
    if (event.key === "Delete") set(initial, true);
    else if (event.key in moves) set(moves[event.key]);
    else return;
    event.preventDefault();
  });

  function edit(open: boolean) {
    input.hidden = !open;
    text.hidden = open;
  }
  function apply() {
    if (input.hidden) return;
    // A comma is a decimal point in many places.
    const typed = parseFloat(input.value.replace(",", ".").replace("−", "-"));
    edit(false);
    if (Number.isFinite(typed)) set(typed);
  }
  text.addEventListener("click", () => {
    input.value = String(value);
    edit(true);
    input.select();
    input.focus();
  });
  input.addEventListener("blur", apply);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") apply();
    else if (event.key === "Escape") edit(false);
    else return;
    event.preventDefault();
    text.focus();
  });

  draw();
  return (next: number, disabled = false) => {
    off = disabled;
    // Not while it is being dragged: the engine's answer trails the pointer.
    if (drag === null && !glide.active) {
      value = next;
      shown = next;
    }
    draw();
  };
}
