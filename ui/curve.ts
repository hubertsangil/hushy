/**
 * What the engine's filters do to each frequency, worked out here so that the
 * line moves with the dot under the pointer. The maths mirrors `engine/src/eq.rs`;
 * change the two together.
 */
export interface Filter {
  kind: "peak" | "low_shelf" | "high_shelf" | "low_pass" | "high_pass";
  frequency: number;
  gain_db: number;
  q: number;
}

/** A function giving the filter's gain in dB at a frequency, at this sample rate. */
export function response({ kind, frequency, gain_db, q }: Filter, rate: number) {
  let g = Math.tan((Math.PI * Math.min(frequency, rate * 0.45)) / rate);
  let k = 1 / q;
  const a = 10 ** (gain_db / 40);
  let m: [number, number, number];
  if (kind === "peak") {
    k /= a;
    m = [1, k * (a * a - 1), 0];
  } else if (kind === "low_shelf") {
    g /= Math.sqrt(a);
    m = [1, k * (a - 1), a * a - 1];
  } else if (kind === "high_shelf") {
    g *= Math.sqrt(a);
    m = [a * a, k * (1 - a) * a, 1 - a * a];
  } else {
    m = kind === "low_pass" ? [0, 0, 1] : [1, -k, -1];
  }
  return (at: number) => {
    const x = Math.tan((Math.PI * Math.min(at, rate * 0.499)) / rate) / g;
    const real = m[0] * (1 - x * x) + m[2];
    const imaginary = x * (m[0] * k + m[1]);
    const power = (real * real + imaginary * imaginary) / ((1 - x * x) ** 2 + k * k * x * x);
    return 10 * Math.log10(Math.max(power, 1e-12));
  };
}

/** The gain of all the filters in a row. */
export function total(filters: Filter[], rate: number) {
  const each = filters.map((filter) => response(filter, rate));
  return (at: number) => each.reduce((sum, gain) => sum + gain(at), 0);
}
