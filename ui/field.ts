import { duration, glider } from "./glide";
import { play } from "./sound";

export interface FieldOptions {
  name: string;
  /** Read out in place of `name`, where that alone says too little. */
  label: string;
  unit: string;
  min: number;
  max: number;
  /** What an arrow key or a notch of the wheel adds; `fine` is used with Shift. */
  step: number;
  fine: number;
  initial: number;
  /** How the value reads; the number and the unit by default. */
  format?: (value: number) => string;
  change: (value: number) => void;
}

/**
 * A value field with its name on the left, built inside `root`. Click it to type
 * a number, scroll over it, or use Up and Down, and Page Up and Down for larger
 * steps. Double-click, or Delete with the whole value selected, restores the
 * default. The returned function shows the engine's value.
 */
export function field(root: HTMLElement, options: FieldOptions) {
  const { name, label, unit, min, max, step, fine, initial, change } = options;
  const format = options.format ?? ((value: number) => `${value} ${unit}`);
  root.classList.add("field", "type-caption");
  root.innerHTML = `<span aria-hidden="true">${name}</span><input inputmode="decimal" aria-label="${label}" />`;
  const input = root.querySelector("input")!;
  let value = initial;
  const glide = glider();

  const draw = () => (input.value = format(value));

  /** The digits shown on the way: whole numbers, unless the fine step is under 1. */
  const grain = (x: number) => (fine < 1 ? Math.round(x * 10) / 10 : Math.round(x));

  /** A reset counts the number to the default, rather than swapping it. */
  function set(next: number, travel = false) {
    const clamped = Math.round(Math.min(max, Math.max(min, next)) * 10) / 10;
    if (clamped === value) return draw();
    if (travel) play("reset");
    const from = value;
    value = clamped;
    glide.cancel();
    if (travel) {
      // Assigning a value drops the selection, which Delete and typing rely on.
      const show = (text: string) => {
        input.value = text;
        if (document.activeElement === input) input.select();
      };
      glide.run(
        duration((clamped - from) / (max - min)) - 60,
        (p) => show(format(grain(from + (clamped - from) * p))),
        () => show(format(value)),
      );
    } else {
      draw();
    }
    change(value);
  }

  /** Takes what was typed, if it is a number that differs from what is shown. */
  function apply() {
    if (input.value === format(value)) return;
    // A comma is a decimal point in many places.
    const typed = parseFloat(input.value.replace(",", "."));
    if (Number.isFinite(typed)) {
      const before = value;
      set(typed);
      if (value !== before) play("confirm");
    } else {
      play("deny");
      draw();
    }
  }

  const wholeSelected = () => input.selectionStart === 0 && input.selectionEnd === input.value.length;
  input.addEventListener("focus", () => input.select());
  input.addEventListener("blur", apply);
  input.addEventListener("dblclick", () => {
    set(initial, true);
    input.select();
  });
  root.addEventListener("wheel", (event) => {
    event.preventDefault();
    play("step");
    set(value - Math.sign(event.deltaY || event.deltaX) * (event.shiftKey ? fine : step));
    input.select();
  });
  input.addEventListener("keydown", (event) => {
    const by = event.shiftKey ? fine : step;
    if (event.key === "ArrowUp" || event.key === "ArrowDown" || event.key === "PageUp" || event.key === "PageDown") play("step");
    if (event.key === "ArrowUp") set(value + by);
    else if (event.key === "ArrowDown") set(value - by);
    else if (event.key === "PageUp") set(value + step * 10);
    else if (event.key === "PageDown") set(value - step * 10);
    // With the whole value selected, as it is on focus, Delete restores the
    // default rather than leaving the field empty.
    else if (event.key === "Delete" && wholeSelected()) set(initial, true);
    else if (event.key === "Enter") apply();
    else if (event.key === "Escape") draw();
    else return;
    input.select();
    event.preventDefault();
  });

  draw();
  return (next: number) => {
    // The engine holds single precision: 0.1 arrives as 0.10000000149.
    value = Math.round(next * 10) / 10;
    // Not over what is being typed.
    if (document.activeElement !== input && !glide.active) draw();
  };
}
