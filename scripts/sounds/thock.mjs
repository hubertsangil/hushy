// Renders Hushy's UI sounds from one synthesized "thock" recipe. No dependencies.
//   node scripts/sounds/thock.mjs [--out inspo/sounds/work/synth] [--only press,detent]
// Every sound is the same voice with different numbers, so they match by construction:
//   body     a few damped resonances that drop a little in pitch (the thock)
//   click    a short, soft, band-passed noise burst (the key hitting)
//   crackle  sparse tiny pings in the tail (the creamy crackle)
//   room     a short, dark, noisy reverb tail
// Output is mono 48 kHz 16-bit WAV, plus an audition.html next to the files.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const SR = 48000;

/** The sounds. f0 Hz; decay s (body); bright Hz (final lowpass); click, crackle, room 0..1; level dBFS peak. */
export const SOUNDS = {
  press:          { label: "Compare: press",   f0: 165, decay: 0.032, bright: 3800, click: 0.45, crackle: 0.5, room: 0.04, level: -8,  len: 0.20 },
  release:        { label: "Compare: release", f0: 230, decay: 0.019, bright: 4600, click: 0.30, crackle: 0.2, room: 0.00, level: -14, len: 0.12 },
  detent:         { label: "Neutral detent",   f0: 330, decay: 0.012, bright: 4200, click: 0.20, crackle: 0.0, room: 0.00, level: -22, len: 0.10 },
  edge:           { label: "Edge",             f0: 120, decay: 0.038, bright: 2600, click: 0.15, crackle: 0.1, room: 0.03, level: -12, len: 0.18 },
  "spot-natural": { label: "Spot: Natural",    f0: 185, decay: 0.025, bright: 4000, click: 0.35, crackle: 0.3, room: 0.08, level: -10, len: 0.24 },
  "spot-warm":    { label: "Spot: Warm",       f0: 140, decay: 0.034, bright: 2800, click: 0.30, crackle: 0.4, room: 0.10, level: -10, len: 0.30 },
  "spot-clear":   { label: "Spot: Clear",      f0: 250, decay: 0.021, bright: 5200, click: 0.40, crackle: 0.3, room: 0.08, level: -10, len: 0.22 },
  "spot-studio":  { label: "Spot: Studio",     f0: 150, decay: 0.034, bright: 3000, click: 0.30, crackle: 0.4, room: 0.10, level: -10, len: 0.26 },
  reset:          { label: "Reset",            f0: 155, decay: 0.036, bright: 3200, click: 0.30, crackle: 0.5, room: 0.10, level: -10, len: 0.22 },

  // The wider vocabulary: one voice, told apart by purpose. Four things change: register (f0),
  // texture (tone: pitched body, thump: noise body, click: the top), length, and gesture (one hit,
  // a rising pair, a falling pair, three rising). Nothing here is a sustained note.
  // Buttons, from lightest to firmest:
  light:         { label: "Light: icon buttons, text actions", f0: 480, tone: 0.15, thump: 0.08, click: 0.8, clickHz: 5200, decay: 0.010, bright: 6500, crackle: 0, room: 0, level: -17, len: 0.05 },
  tap:           { label: "Tap: buttons",              f0: 260, tone: 0.25, thump: 0.25, click: 0.9, clickHz: 3800, decay: 0.012, bright: 6000, crackle: 0.1, room: 0, level: -12, len: 0.07 },
  primary:       { label: "Primary: main action",      f0: 130, tone: 0.8,  thump: 0.9,  click: 0.4, clickHz: 2400, decay: 0.045, bright: 3000, crackle: 0.5, room: 0.08, level: -8, len: 0.22 },
  // Choosing one of several: a single pock that slides up into place.
  select:        { label: "Select: segment, radio, option", f0: 215, tone: 0.7, thump: 0.5, click: 0.3, clickHz: 3000, decay: 0.020, bright: 4200, crackle: 0.35, room: 0.03, level: -11, len: 0.12, bend: -0.28 },
  // Two states: a pair that rises for on, falls (softer, darker) for off.
  on:            { label: "On: toggle, mute, bypass",  f0: 170, tone: 0.5, thump: 0.5, click: 0.5, clickHz: 3400, decay: 0.022, bright: 4600, crackle: 0.25, room: 0.04, level: -9, len: 0.09,
                   then: [{ at: 0.05, f0: 255, level: -10, len: 0.13 }] },
  off:           { label: "Off",                       f0: 250, tone: 0.4, thump: 0.55, click: 0.25, clickHz: 2600, decay: 0.022, bright: 3200, crackle: 0.15, room: 0.03, level: -13, len: 0.09,
                   then: [{ at: 0.05, f0: 160, level: -14, len: 0.14 }] },
  // The big one: noise cancelling. A low knock, then a second hit that rises or falls. (The first version, kept on purpose.)
  "power-on":    { label: "Power on: noise cancelling", f0: 120, decay: 0.040, bright: 3000, click: 0.35, crackle: 0.5, room: 0.10, level: -8, len: 0.14, bend: -0.15,
                   then: [{ at: 0.07, f0: 240, level: -11, bend: 0.08, len: 0.2 }] },
  "power-off":   { label: "Power off",                 f0: 140, decay: 0.040, bright: 2600, click: 0.20, crackle: 0.3, room: 0.08, level: -10, len: 0.14, bend: 0.22,
                   then: [{ at: 0.06, f0: 95, level: -13, len: 0.2 }] },
  // Surfaces appearing: a soft swell up; and back down, shorter and quieter.
  open:          { label: "Open: menu, dialog",        f0: 165, tone: 0.9, thump: 0.3, click: 0.15, clickHz: 2200, decay: 0.050, bright: 3000, crackle: 0.1, room: 0.14, level: -12, len: 0.24, bend: -0.22 },
  close:         { label: "Close",                     f0: 140, tone: 0.4, thump: 0.6, click: 0.1, clickHz: 2000, decay: 0.022, bright: 2400, crackle: 0.05, room: 0.04, level: -16, len: 0.11, bend: 0.25 },
  // Small things in a drag or a list.
  step:          { label: "Step: menu keys, wheel",    f0: 640, tone: 0.1, thump: 0.05, click: 0.7, clickHz: 5600, decay: 0.006, bright: 7000, crackle: 0, room: 0, level: -26, len: 0.035 },
  grab:          { label: "Grab: fader, band",         f0: 95,  tone: 0.6, thump: 1.1, click: 0.03, clickHz: 1800, decay: 0.022, bright: 1400, crackle: 0, room: 0, level: -15, len: 0.09 },
  // Answers: a bright rising pair, a dull falling pair, three rising.
  confirm:       { label: "Confirm: value taken",      f0: 235, tone: 0.3, thump: 0.25, click: 0.9, clickHz: 4400, decay: 0.014, bright: 6000, crackle: 0.1, room: 0.03, level: -11, len: 0.07,
                   then: [{ at: 0.055, f0: 350, level: -12, len: 0.09 }] },
  deny:          { label: "Deny: refused",             f0: 120, tone: 0.5, thump: 0.8, click: 0.1, clickHz: 1800, decay: 0.032, bright: 2200, crackle: 0.1, room: 0.03, level: -11, len: 0.12, bend: 0.18,
                   then: [{ at: 0.075, f0: 100, level: -12 }] },
  done:          { label: "Done: setup complete",      f0: 175, tone: 0.5, thump: 0.5, click: 0.5, clickHz: 3400, decay: 0.026, bright: 4200, crackle: 0.3, room: 0.08, level: -12, len: 0.12,
                   then: [{ at: 0.06, f0: 220, level: -12 }, { at: 0.12, f0: 280, level: -11, len: 0.26 }] },
  reset:          { label: "Reset",            f0: 155, decay: 0.036, bright: 3200, click: 0.30, crackle: 0.5, room: 0.10, level: -10, len: 0.22 },
};

/** One sound per column of the pad's dots: warm and low on the left, bright and high on the right. */
export const COLUMNS = 24;
export const dot = (c) => ({
  label: `Dot ${c + 1}`, f0: 150 * Math.pow(2.6, c / (COLUMNS - 1)), decay: 0.03, ring: 0, noTing: true, tone: 0.3, thump: 1.1,
  bright: 3000 + 2200 * (c / (COLUMNS - 1)), click: 0.25, crackle: 0.25, room: 0.12, level: -20, len: 0.14,
});

function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** RBJ biquad, applied in place. */
function biquad(x, type, f, q = 0.707) {
  const w = (2 * Math.PI * f) / SR;
  const [c, s] = [Math.cos(w), Math.sin(w)];
  const a = s / (2 * q);
  let [b0, b1, b2] = type === "lp" ? [(1 - c) / 2, 1 - c, (1 - c) / 2] : [a, 0, -a]; // lp or bandpass
  const [a0, a1, a2] = [1 + a, -2 * c, 1 - a];
  [b0, b1, b2] = [b0 / a0, b1 / a0, b2 / a0];
  const [na1, na2] = [a1 / a0, a2 / a0];
  let [x1, x2, y1, y2] = [0, 0, 0, 0];
  for (let i = 0; i < x.length; i++) {
    const y = b0 * x[i] + b1 * x1 + b2 * x2 - na1 * y1 - na2 * y2;
    [x2, x1, y2, y1] = [x1, x[i], y1, y];
    x[i] = y;
  }
  return x;
}

function renderHit(p, seed = 7) {
  const n = Math.ceil(SR * p.len);
  const rand = rng(seed);
  const out = new Float32Array(n);

  // Body: three damped modes; the pitch falls about 12% in the first 12 ms.
  const modes = [[1, 0.35, 1], [2.37, 0.3, 0.55], [3.91, 0.25, 0.35]];
  for (const [ratio, gain, shorter] of p.noTing ? modes.slice(0, 2) : modes) {
    let phase = 0;
    for (let i = 0; i < n; i++) {
      const t = i / SR;
      const f = p.f0 * ratio * (1 + (p.bend ?? 0.12) * Math.exp(-t / 0.012));
      phase += (2 * Math.PI * f) / SR;
      const env = Math.exp(-t / (p.decay * shorter)) * (1 - Math.exp(-t / 0.0006));
      out[i] += Math.sin(phase) * gain * env * (p.tone ?? 1);
    }
  }

  // Ring: one soft, long mode under the knock, so a sound can carry on and overlap the next.
  if (p.ring) {
    let phase = 0;
    for (let i = 0; i < n; i++) {
      const t = i / SR;
      phase += (2 * Math.PI * p.f0 * 2.37) / SR;
      out[i] += Math.sin(phase) * 0.5 * Math.exp(-t / p.ring) * (1 - Math.exp(-t / 0.002));
    }
  }

  // Thump: low-passed noise that dies in about half the body's decay. This is most of the knock.
  const thump = new Float32Array(n);
  for (let i = 0; i < n; i++) thump[i] = (rand() * 2 - 1) * Math.exp(-i / (SR * p.decay * 0.45));
  biquad(thump, "lp", p.f0 * 4.5, 0.7);
  for (let i = 0; i < n; i++) out[i] += thump[i] * (p.thump ?? 0.45);

  // Click: 7 ms of noise, band-passed and soft.
  const click = new Float32Array(Math.ceil(SR * 0.007));
  for (let i = 0; i < click.length; i++) click[i] = (rand() * 2 - 1) * Math.exp(-i / (SR * 0.0016));
  biquad(click, "bp", p.clickHz ?? 3200, 0.8);
  for (let i = 0; i < click.length; i++) out[i] += click[i] * p.click * 14;

  // Crackle: sparse tiny pings, thinning out over the tail.
  const pings = Math.round(p.crackle * 14);
  for (let k = 0; k < pings; k++) {
    const at = Math.floor(SR * (0.012 + Math.pow(rand(), 1.6) * (p.len - 0.05)));
    const amp = (0.025 + rand() * 0.07) * p.crackle * Math.exp(-at / (SR * p.len * 0.6));
    const f = 2200 + rand() * 3200;
    if (p.noTing) {
      // Noise, not a tone: a tick with no pitch to hear.
      const ping = new Float32Array(90);
      for (let i = 0; i < 90; i++) ping[i] = (rand() * 2 - 1) * Math.exp(-i / 14);
      biquad(ping, "bp", 1600 + (f - 2200) * 0.25, 0.8);
      for (let i = 0; i < 90 && at + i < n; i++) out[at + i] += ping[i] * amp * 2.2;
    } else {
      for (let i = 0; i < 90 && at + i < n; i++) out[at + i] += Math.sin((2 * Math.PI * f * i) / SR) * amp * Math.exp(-i / 18);
    }
  }

  // Warmth: a soft clip, then the lowpass.
  for (let i = 0; i < n; i++) out[i] = Math.tanh(out[i] * 1.5) / Math.tanh(1.5);
  biquad(out, "lp", p.bright, 0.6);

  // Room: a dark, noisy, exponentially decaying tail, mixed in.
  if (p.room > 0) {
    const ir = new Float32Array(Math.ceil(SR * 0.16));
    for (let i = 0; i < ir.length; i++) ir[i] = (rand() * 2 - 1) * Math.exp(-i / (SR * 0.045));
    biquad(ir, "lp", 2200, 0.5);
    const wet = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      if (out[i] === 0) continue;
      const m = Math.min(ir.length, n - i);
      for (let j = 0; j < m; j++) wet[i + j] += out[i] * ir[j];
    }
    let peak = 1e-9;
    for (const v of wet) peak = Math.max(peak, Math.abs(v));
    for (let i = 0; i < n; i++) out[i] += (wet[i] / peak) * p.room * 0.9;
  }

  // Edges: a 2 ms fade in, a 30 ms fade out; then the level.
  const [fi, fo] = [Math.floor(SR * 0.003), Math.floor(SR * 0.03)];
  for (let i = 0; i < fi; i++) out[i] *= i / fi;
  for (let i = 0; i < fo; i++) out[n - 1 - i] *= i / fo;
  let peak = 1e-9;
  for (const v of out) peak = Math.max(peak, Math.abs(v));
  const g = Math.pow(10, p.level / 20) / peak;
  for (let i = 0; i < n; i++) out[i] *= g;
  return out;
}

/** One sound: a hit, and optionally `then` hits after it ({ at: seconds, ...changes }), mixed at their own levels. */
export function render(p, seed = 7) {
  const hits = [[0, renderHit(p, seed)]];
  for (const next of p.then ?? []) {
    const { at, ...changes } = next;
    hits.push([Math.floor(SR * at), renderHit({ ...p, then: undefined, ...changes }, seed)]);
  }
  const out = new Float32Array(Math.max(...hits.map(([off, h]) => off + h.length)));
  for (const [off, h] of hits) for (let i = 0; i < h.length; i++) out[off + i] += h[i];
  return out;
}

export function wav(samples) {
  const buf = Buffer.alloc(44 + samples.length * 2);
  buf.write("RIFF", 0);
  buf.writeUInt32LE(36 + samples.length * 2, 4);
  buf.write("WAVEfmt ", 8);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(SR, 24);
  buf.writeUInt32LE(SR * 2, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write("data", 36);
  buf.writeUInt32LE(samples.length * 2, 40);
  samples.forEach((v, i) => buf.writeInt16LE(Math.round(Math.max(-1, Math.min(1, v)) * 32767), 44 + i * 2));
  return buf;
}

if (process.argv[1] && import.meta.url === `file:///${process.argv[1].replace(/\\/g, "/")}`) {
  const arg = (name) => {
    const i = process.argv.indexOf(`--${name}`);
    return i > 0 ? process.argv[i + 1] : undefined;
  };
  const dir = arg("out") ?? join("inspo", "sounds", "work", "synth");
  const only = arg("only")?.split(",");
  mkdirSync(dir, { recursive: true });
  const rows = [];
  for (const [name, p] of Object.entries(SOUNDS)) {
    if (only && !only.includes(name)) continue;
    writeFileSync(join(dir, `${name}.wav`), wav(render(p)));
    rows.push(`<div class="r"><span>${p.label}</span><audio controls preload="auto" src="${name}.wav"></audio></div>`);
    console.log(`${name}.wav`);
  }
  // Dots: all 24, plus a simulated drag across them, left to right, at two speeds.
  const dots = Array.from({ length: COLUMNS }, (_, c) => render(dot(c), 7 + c));
  dots.forEach((d, c) => writeFileSync(join(dir, `dot-${String(c).padStart(2, "0")}.wav`), wav(d)));
  const sweep = (name, gap) => {
    const mix = new Float32Array(Math.ceil(SR * (COLUMNS * gap + 0.7)));
    dots.forEach((d, c) => d.forEach((v, i) => (mix[Math.floor(SR * gap * c) + i] += v)));
    let peak = 1e-9;
    for (const v of mix) peak = Math.max(peak, Math.abs(v));
    for (let i = 0; i < mix.length; i++) mix[i] *= 0.4 / peak;
    writeFileSync(join(dir, `${name}.wav`), wav(mix));
    return `<div class="r"><span>${name.replace("-", " ")}</span><audio controls preload="auto" src="${name}.wav"></audio></div>`;
  };
  rows.unshift(
    sweep("drag-slow", 0.09),
    sweep("drag-fast", 0.03),
    ...[0, 12, 23].map((c) => `<div class="r"><span>Single dot ${c + 1}</span><audio controls preload="auto" src="dot-${String(c).padStart(2, "0")}.wav"></audio></div>`),
  );
  writeFileSync(
    join(dir, "audition.html"),
    `<!doctype html><meta charset="utf-8"><title>Voice pad: synthesized</title>
<style>body{font:14px system-ui;background:#111;color:#eee;padding:24px;max-width:640px}.r{display:flex;justify-content:space-between;align-items:center;padding:8px 0;border-bottom:1px solid #333}</style>
<h3>Voice pad v3</h3>${rows.join("\n")}`,
  );
}
