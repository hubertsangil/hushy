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

  const draw = () => (input.value = format(value));

  function set(next: number) {
    const clamped = Math.round(Math.min(max, Math.max(min, next)) * 10) / 10;
    if (clamped === value) return draw();
    value = clamped;
    draw();
    change(value);
  }

  /** Takes what was typed, if it is a number that differs from what is shown. */
  function apply() {
    if (input.value === format(value)) return;
    // A comma is a decimal point in many places.
    const typed = parseFloat(input.value.replace(",", "."));
    if (Number.isFinite(typed)) set(typed);
    else draw();
  }

  const wholeSelected = () => input.selectionStart === 0 && input.selectionEnd === input.value.length;
  input.addEventListener("focus", () => input.select());
  input.addEventListener("blur", apply);
  input.addEventListener("dblclick", () => {
    set(initial);
    input.select();
  });
  root.addEventListener("wheel", (event) => {
    event.preventDefault();
    set(value - Math.sign(event.deltaY || event.deltaX) * (event.shiftKey ? fine : step));
    input.select();
  });
  input.addEventListener("keydown", (event) => {
    const by = event.shiftKey ? fine : step;
    if (event.key === "ArrowUp") set(value + by);
    else if (event.key === "ArrowDown") set(value - by);
    else if (event.key === "PageUp") set(value + step * 10);
    else if (event.key === "PageDown") set(value - step * 10);
    // With the whole value selected, as it is on focus, Delete restores the
    // default rather than leaving the field empty.
    else if (event.key === "Delete" && wholeSelected()) set(initial);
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
    if (document.activeElement !== input) draw();
  };
}
