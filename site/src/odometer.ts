const reduced = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Two turns of the digits, so that a wheel can roll on from 9 to 0 without going back. */
const CELLS = 20;
const at = (cell: number) => `translateY(${(-cell / CELLS) * 100}%)`;

interface Wheel {
  wheel: HTMLElement;
  strip: HTMLElement;
  digit: number;
  roll: Animation | null;
}

function make(): Wheel {
  const wheel = document.createElement("span");
  const strip = document.createElement("span");
  wheel.className = "wheel";
  strip.className = "strip";
  for (let i = 0; i < CELLS; i++) {
    const cell = document.createElement("span");
    cell.textContent = String(i % 10);
    strip.append(cell);
  }
  wheel.append(strip);
  return { wheel, strip, digit: 0, roll: null };
}

/**
 * A number on wheels, as in a car's odometer, with a comma at each thousand. A wheel always rolls forward,
 * past 9 to 0. A new value during a roll starts from where the wheel is, so fast changes do not jump.
 */
export function odometer(el: HTMLElement) {
  const wheels: Wheel[] = []; // the ones last
  el.classList.add("odometer");

  function fit(digits: number) {
    if (wheels.length === digits) return;
    while (wheels.length < digits) wheels.unshift(make());
    while (wheels.length > digits) wheels.shift();
    el.replaceChildren(...wheels.flatMap(({ wheel }, i) => (i && (digits - i) % 3 === 0 ? [",", wheel] : [wheel])));
  }

  return (value: number, animate = true) => {
    const text = String(value);
    fit(text.length);
    for (const [i, w] of wheels.entries()) {
      const digit = Number(text[i]);
      if (digit === w.digit) continue;
      w.digit = digit;
      const strip = w.strip.getBoundingClientRect();
      const height = strip.height / CELLS; // 0 where the number is hidden
      // To a hundredth, so that a wheel at rest on 9 does not read as just past it.
      const from = height ? (Math.round(((w.wheel.getBoundingClientRect().top - strip.top) / height) * 100) / 100) % 10 : 0;
      w.roll?.cancel();
      w.strip.style.transform = at(digit);
      if (!animate || !height || reduced()) continue;
      const to = digit < from ? digit + 10 : digit;
      w.roll = w.strip.animate([{ transform: at(from) }, { transform: at(to) }], { duration: 600, easing: "cubic-bezier(0.23, 1, 0.32, 1)" });
    }
  };
}
