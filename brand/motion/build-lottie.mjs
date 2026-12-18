// Builds the Hushy splash/marketing Lottie from the shipped lockup SVG.
// Run: node build-lottie.mjs   -> hushy-splash-white.json, hushy-splash-black.json
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const svg = readFileSync(join(here, "../kit/svg/lockup-horizontal-white.svg"), "utf8");

const FR = 60, OP = 240, W = 1000, H = 420;
const OX = (W - 837) / 2, OY = (H - 256) / 2;
const gx = Number(/translate\((-?[\d.]+) 0\)/.exec(svg)[1]);

// ---------- parse the SVG ----------
const dots = [...svg.matchAll(/<circle cx="([\d.]+)" cy="([\d.]+)" r="([\d.]+)"/g)]
  .map(m => ({ x: +m[1] + gx + OX, y: +m[2] + OY, r: +m[3] }));
const cx0 = 128 + gx + OX, cy0 = 128 + OY;
for (const d of dots) {
  const dy = d.y - cy0, dx = d.x - cx0;
  const rr = Math.round(dy / 29.44), q = (dx - 17 * rr) / 34;
  const qq = Math.round(q);
  d.ring = Math.max(Math.abs(rr), Math.abs(qq), Math.abs(qq + rr));
}
const wm = /<path transform="translate\(([\d.]+) ([\d.]+)\) scale\(([\d.]+)\)" d="([^"]+)"/.exec(svg);
const [tx, ty, sc] = [+wm[1] + gx + OX, +wm[2] + OY, +wm[3]];

function glyphs(d) {
  const toks = d.match(/[A-Za-z]|-?\d*\.?\d+(?:e-?\d+)?/g);
  const subs = []; let cur = null, i = 0, px = 0, py = 0;
  const num = () => parseFloat(toks[i++]);
  const P = (x, y) => [tx + sc * x, ty + sc * y];
  while (i < toks.length) {
    const c = toks[i++];
    if (c === "M") { px = num(); py = num(); cur = { v: [P(px, py)], i: [[0, 0]], o: [[0, 0]], closed: true }; subs.push(cur); }
    else if (c === "L" || c === "H" || c === "V") {
      if (c === "L") { px = num(); py = num(); } else if (c === "H") px = num(); else py = num();
      cur.v.push(P(px, py)); cur.i.push([0, 0]); cur.o.push([0, 0]);
    } else if (c === "Q") {
      const qx = num(), qy = num(), x = num(), y = num();
      const c1 = [px + 2 / 3 * (qx - px), py + 2 / 3 * (qy - py)], c2 = [x + 2 / 3 * (qx - x), y + 2 / 3 * (qy - y)];
      const a = P(px, py), b = P(x, y), p1 = P(...c1), p2 = P(...c2);
      cur.o[cur.o.length - 1] = [p1[0] - a[0], p1[1] - a[1]];
      cur.v.push(b); cur.i.push([p2[0] - b[0], p2[1] - b[1]]); cur.o.push([0, 0]);
      px = x; py = y;
    } else if (c === "Z") {
      const f = cur.v[0], l = cur.v[cur.v.length - 1];
      if (Math.hypot(f[0] - l[0], f[1] - l[1]) < 1e-6) { cur.i[0] = cur.i[cur.i.length - 1]; cur.v.pop(); cur.i.pop(); cur.o.pop(); }
    } else throw new Error("unsupported path command " + c);
  }
  return subs;
}
// one glyph = one subpath, except holes; group by horizontal overlap
const subs = glyphs(wm[4]);
const bbox = s => { const xs = s.v.map(p => p[0]), ys = s.v.map(p => p[1]); return [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]; };
const letters = subs.map(s => ({ paths: [s], bb: bbox(s) })).sort((a, b) => a.bb[0] - b.bb[0]);
if (letters.length !== 5) throw new Error("expected 5 glyphs, got " + letters.length);
const baseline = ty;

// ---------- motion helpers ----------
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const mul = seed => () => { seed |= 0; seed = (seed + 0x6D2B79F5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const hash = (...a) => mul(a.reduce((h, n) => (Math.imul(h ^ (n + 0x9e37), 0x85ebca6b) >>> 0), 2166136261))();
/** Underdamped spring 0 -> 1 (overshoots), t in seconds. */
const spr = (t, w, z) => { if (t <= 0) return 0; const wd = w * Math.sqrt(1 - z * z); return 1 - Math.exp(-z * w * t) * (Math.cos(wd * t) + (z * w / wd) * Math.sin(wd * t)); };
/** Damped ring-down impulse: swells then settles, roughly 0..1..-.3..0. */
const bump = t => t <= 0 ? 0 : Math.exp(-6 * t) * Math.sin(2 * Math.PI * 3.1 * t) * 1.45;
const f2t = f => f / FR;

const round = (v, n) => { const k = 10 ** n; return Math.round(v * k) / k; };
function prop(fn, dims, digits, step = 3) {
  const frames = []; for (let f = 0; f < OP; f += step) frames.push(f); frames.push(OP - 1);
  const vals = frames.map(f => { const v = fn(f); return (Array.isArray(v) ? v : [v]).map(x => round(x, digits)); });
  if (vals.every(v => v.every((x, k) => x === vals[0][k]))) return { a: 0, k: dims === 1 ? vals[0][0] : [...vals[0], ...(dims === 3 ? [0] : [])] };
  const keep = [];
  for (let n = 0; n < frames.length; n++) {
    const same = (a, b) => a.every((x, k) => x === b[k]);
    if (n > 0 && n < frames.length - 1 && same(vals[n], vals[n - 1]) && same(vals[n], vals[n + 1])) continue;
    keep.push(n);
  }
  const k = keep.map((n, idx) => {
    const s = dims === 3 ? [...vals[n], 100] : vals[n];
    const out = { t: frames[n], s: dims === 1 ? s : s };
    if (idx < keep.length - 1) { out.i = { x: 1, y: 1 }; out.o = { x: 0, y: 0 }; }
    return out;
  });
  return { a: 1, k };
}
const stat = k => ({ a: 0, k });
const TR = { ty: "tr", p: stat([0, 0]), a: stat([0, 0]), s: stat([100, 100]), r: stat(0), o: stat(100), sk: stat(0), sa: stat(0) };

// ---------- choreography (frames @60) ----------
const T_HUSH = 34;            // the "shh": noise snaps into the mesh
const RING_DELAY = 5;         // center answers first, outer rings trail it
const T_LETTERS = 58;         // wordmark starts popping in
const LETTER_STEP = 6;
const PULSES = [{ f: 118, amp: 1 }, { f: 150, amp: 0.7 }, { f: 176, amp: 0.4 }]; // "hu-sh-y" voice swells
const SWELL = [0.30, 0.19, 0.10, 0.05];
const centerPos = [cx0, cy0];

function dotA(d, idx, f) {
  const t = f2t(f);
  const rnd = k => hash(idx, k);
  const ang = rnd(1) * Math.PI * 2, rad = 50 + rnd(2) * 130;
  const sx = Math.cos(ang) * rad, sy = Math.sin(ang) * rad;
  const hop = Math.floor(f / 6);
  const jx = (hash(idx, 100 + hop) - 0.5) * 26, jy = (hash(idx, 200 + hop) - 0.5) * 26;
  const nScale = 0.55 + hash(idx, 300 + hop) * 1.5;
  const nOp = 0.2 + hash(idx, 400 + hop) * 0.65;
  const delay = f2t(T_HUSH + d.ring * RING_DELAY + rnd(3) * 3);
  const p = spr(t - delay, 21, 0.46);
  const w = clamp(1 - p, 0, 1);                       // noise weight
  const home = [d.x, d.y];
  // pulse swells push the ring out from the mesh center and size it up
  let sw = 0;
  for (const pu of PULSES) sw += pu.amp * bump(t - f2t(pu.f + d.ring * 3));
  const sRing = 1 + SWELL[d.ring] * sw;
  const rel = [(home[0] - cx0) * sRing, (home[1] - cy0) * sRing];
  const base = [cx0 + rel[0], cy0 + rel[1]];
  const noisy = [cx0 + sx + jx * 0.6 + (home[0] - cx0) * 0.3, cy0 + sy + jy * 0.6 + (home[1] - cy0) * 0.3];
  const pos = [noisy[0] + (base[0] - noisy[0]) * p, noisy[1] + (base[1] - noisy[1]) * p];
  const scl = (nScale + (1 - nScale) * p) * (1 + SWELL[d.ring] * sw * 0.9);
  const fadeIn = clamp(f / 8);
  const op = fadeIn * (nOp + (1 - nOp) * clamp(p));
  return { pos, scl: scl * 100, op: op * 100, w };
}

function letterA(L, i, f) {
  const t = f2t(f);
  const d = f2t(T_LETTERS + i * LETTER_STEP);
  const p = spr(t - d, 24, 0.4);
  const rot0 = [-16, 12, -12, 14, -18][i];
  let y = (1 - p) * 90, rot = (1 - p) * rot0;
  let sx = 1 + (1 - p) * -0.3 + (p - 1) * -0.0, sy = 1 + (1 - p) * 0.0;
  sx = 0.55 + 0.45 * p; sy = 0.55 + 0.45 * p;
  // voice pulses travel through the word, a beat behind the mesh
  let w = 0;
  for (const pu of PULSES) w += pu.amp * bump(t - f2t(pu.f + 8 + i * 4));
  y += -16 * w; sy *= 1 + 0.07 * w; sx *= 1 - 0.03 * w; rot += (i % 2 ? -1 : 1) * 3.5 * w;
  const op = clamp((t - d) * FR / 5) * 100;
  return { pos: [(L.bb[0] + L.bb[1]) / 2, baseline + y], scl: [sx * 100, sy * 100], rot, op };
}

// ---------- idea B: wave (dots fly in, stretch into a moving waveform, then pulse back into the mesh as dots) ----------
const sstep = u => { u = clamp(u); return u * u * (3 - 2 * u); };
const order = dots.map((_, i) => i).sort((a, b) => dots[a].x - dots[b].x || dots[a].y - dots[b].y);
order.forEach((di, rank) => { dots[di].rank = rank; });
const WV = { PITCH: 12.5, W: 7, CX: W / 2, CY: cy0, FLAT: 80, FORM: 108, STRETCH: 34 };
const W_PULSES = [{ f: 164, a: 1 }, { f: 188, a: 0.7 }, { f: 210, a: 0.4 }];
/** Height of bar `i` at frame f: a bell envelope with two travelling harmonics, like a voice waveform. */
function waveH(i, f) {
  // every bar bounces up and down in place (no travelling phase): a fixed bell envelope and bar-to-bar shape,
  // times a per-bar pulse with its own timing so neighbours rise and fall out of step, like an equalizer
  const env = Math.pow(Math.sin(Math.PI * (0.05 + 0.9 * i / 36)), 1.2);
  const shape = 0.6 + 0.4 * Math.sin(2 * Math.PI * i / 9.3 + 1);
  const phase = 2 * Math.PI * hash(i, 4242);
  const pulse = 0.5 + 0.5 * Math.sin(2 * Math.PI * f / 36 + phase);
  const breathe = 0.88 + 0.12 * Math.sin(2 * Math.PI * f / 90);
  return 16 + 175 * env * shape * breathe * (0.12 + 0.88 * pulse);
}
function dotW(d, idx, f) {
  const t = f2t(f), edge = Math.abs(d.rank - 18), rnd = k => hash(idx, 1000 + k);
  const slot = [WV.CX + (d.rank - 18) * WV.PITCH, WV.CY];
  const ang = rnd(1) * Math.PI * 2, start = [WV.CX + Math.cos(ang) * 680, WV.CY + Math.sin(ang) * 520];
  const fly = spr(t - f2t(2 + edge * 0.6 + rnd(2) * 3), 18, 0.62);               // 1. fly in to a flat line of dots
  const p0 = [start[0] + (slot[0] - start[0]) * fly, start[1] + (slot[1] - start[1]) * fly];
  const st = spr(t - f2t(WV.STRETCH + edge * 0.7), 24, 0.5);                         // 2. stretch into the waveform
  const flat = spr(t - f2t(WV.FLAT + edge * 0.5), 18, 0.85);                        //    the wave dies back to a flat line: silence
  const H = WV.W + (waveH(d.rank, f) - WV.W) * st * (1 - clamp(flat, 0, 1));
  const tf = f2t(WV.FORM + d.ring * 6 + rnd(3) * 3);
  const q = spr(t - tf, 19, 0.5);                                                    // 3. pulse back into a dot, centre first
  const qp = spr(t - tf, 11, 0.8);                                                   //    while it swirls around the mesh to its place
  let sw = 0; for (const p of W_PULSES) sw += p.a * bump(t - f2t(p.f + d.ring * 3));
  const sR = 1 + SWELL[d.ring] * 1.6 * sw, grow = 1 + SWELL[d.ring] * 0.9 * sw;
  const home = [cx0 + (d.x - cx0) * sR, cy0 + (d.y - cy0) * sR];
  const a0 = Math.atan2(slot[1] - cy0, slot[0] - cx0), r0 = Math.hypot(slot[0] - cx0, slot[1] - cy0);
  const a1 = Math.atan2(home[1] - cy0, home[0] - cx0), r1 = Math.hypot(home[0] - cx0, home[1] - cy0);
  const turn = ((a1 - a0) % (2 * Math.PI) + 2 * Math.PI) % (2 * Math.PI) + 2 * Math.PI;   // one full lap, clockwise
  const a = a0 + turn * qp, r = r0 + (r1 - r0) * qp;
  return { pos: qp === 0 ? p0 : [cx0 + Math.cos(a) * r, cy0 + Math.sin(a) * r],
    w: Math.max(d.r, WV.W + (2 * d.r - WV.W) * q) * grow, h: Math.max(d.r * 1.2, H + (2 * d.r - H) * q) * grow, op: clamp(f / 4) * 100 };
}
function letterW(L, i, f) {
  const t = f2t(f), d = f2t(WV.FORM + 24 + i * 6), p = spr(t - d, 24, 0.4);
  let w = 0; for (const pu of W_PULSES) w += pu.a * bump(t - f2t(pu.f + 8 + i * 4));
  const s = 0.55 + 0.45 * p;
  return { pos: [(L.bb[0] + L.bb[1]) / 2, baseline + (1 - p) * 70 - 16 * w], scl: [s * 100 * (1 - 0.03 * w), s * 100 * (1 + 0.07 * w)],
    rot: (1 - p) * [-14, 10, -12, 12, -16][i] + (i % 2 ? -3.5 : 3.5) * w, op: clamp((t - d) * FR / 5) * 100 };
}

// ---------- idea C: echo (a kick drum drives the mesh, the word is shouted and the delay echoes it out) ----------
const KICKS = [{ f: 8, a: 1 }, { f: 34, a: 0.7 }, { f: 52, a: 0.7 }, { f: 70, a: 0.7 }, { f: 92, a: 1.3 }];
const SHH = 158;
const shh = f => sstep((f - SHH) / 6) * (1 - sstep((f - SHH - 14) / 16));   // the "shh": everything tucks in, then relaxes
const wcx = (letters[0].bb[0] + letters[4].bb[1]) / 2, wcy = baseline - 45;
const letterFirst = [34, 34, 52, 52, 70];
function dotE(d, idx, f) {
  const t = f2t(f);
  const born = f2t(4 + d.ring * 3), p = spr(t - born, 22, 0.4);
  let sw = 0; for (const k of KICKS) sw += k.a * bump(t - f2t(k.f + d.ring * 3));
  const q = shh(f);
  const sR = (1 + SWELL[d.ring] * 1.7 * sw) * (1 - 0.1 * q * (d.ring + 1) / 4);
  const s = p * (1 + SWELL[d.ring] * 1.2 * sw) * (1 - 0.08 * q);
  return { pos: [cx0 + (d.x - cx0) * sR, cy0 + (d.y - cy0) * sR], scl: s * 100, op: clamp((t - born) * FR / 3) * (1 - (d.ring === 3 ? 0.4 * q : 0)) * 100 };
}
function letterE(L, i, f) {
  const t = f2t(f), cxL = (L.bb[0] + L.bb[1]) / 2, d = f2t(letterFirst[i] + (i % 2 ? 3 : 0));
  const p = spr(t - d, 26, 0.42);
  let w = 0; for (const k of KICKS.slice(1)) w += k.a * bump(t - f2t(k.f + 4 + i * 2)) * (k.f >= 92 ? 1 : 0.25);
  const q = shh(f);
  const sx = (1.35 - 0.35 * p) * (1 + 0.04 * w) * (1 - 0.05 * q), sy = (0.45 + 0.55 * p) * (1 + 0.1 * w) * (1 - 0.05 * q);
  return { pos: [cxL, baseline - (1 - p) * 70 - 20 * Math.max(0, w) * (f2t(f) > f2t(92) ? 1 : 0.3)], scl: [sx * 100, sy * 100], rot: (1 - p) * [-12, 9, -10, 11, -14][i] + (i % 2 ? -2 : 2) * w, op: clamp((t - d) * FR / 3) * 100 };
}
function ghostE(L, i, n, f) {
  const start = KICKS[4].f + 2 + n * 15, u = clamp((f - start) / 46), e = 1 - Math.pow(1 - u, 2.6);
  const s = 1 + (0.16 + 0.1 * n) * e, cxL = (L.bb[0] + L.bb[1]) / 2;
  return { pos: [wcx + (cxL - wcx) * s, wcy + (baseline - wcy) * s], scl: [s * 100, s * 100], rot: 0, op: f < start ? 0 : (0.42 - 0.12 * n) * Math.pow(1 - u, 1.3) * 100 };
}

const IDEAS = {
  hush: { file: "hushy-splash", dot: dotA, letter: letterA, marker: 100,
    ripples: () => [{ f: T_HUSH, size: 360, w: 3, a: 55 }, ...PULSES.map(p => ({ f: p.f + 2, size: 150 * (0.6 + p.amp * 0.5), w: 2, a: 35 * p.amp + 12 }))] },
  wave: { file: "hushy-wave", dot: dotW, letter: letterW, bars: true, blur: true, marker: 165,
    ripples: () => [{ f: WV.FORM + 6, size: 300, w: 3, a: 50 }, ...W_PULSES.map(p => ({ f: p.f + 2, size: 130 + 70 * p.a, w: 2, a: 20 + 18 * p.a }))] },
  echo: { file: "hushy-echo", dot: dotE, letter: letterE, ghost: ghostE, ghosts: 3, marker: 130,
    ripples: () => KICKS.map(k => ({ f: k.f, size: 120 + 90 * k.a, w: 2, a: 22 + 18 * k.a })) },
};

// ---------- layers ----------
function build(color, name, idea) {
  const col = color === "white" ? [1, 1, 1, 1] : [0, 0, 0, 1];
  const layers = []; let ind = 1;
  const base = (nm, ks, shapes) => ({ ddd: 0, ind: ind++, ty: 4, nm, sr: 1, ks, ao: 0, shapes, ip: 0, op: OP, st: 0, bm: 0 });
  const fill = { ty: "fl", c: stat(col), o: stat(100), r: 1, bm: 0, nm: "fill" };

  letters.forEach((L, i) => {
    const LS = idea.blur ? (f => {            // motion blur: stretch along the motion, thin out a little
      const q = idea.letter(L, i, f), a = idea.letter(L, i, f - 1).pos, b = idea.letter(L, i, f + 1).pos;
      const vx = Math.abs(b[0] - a[0]) / 2, vy = Math.abs(b[1] - a[1]) / 2;
      return { ...q, scl: [q.scl[0] * (1 + Math.min(0.18, vx * 0.012)), q.scl[1] * (1 + Math.min(0.18, vy * 0.012))], op: q.op * (1 - Math.min(0.2, (vx + vy) * 0.01)) };
    }) : (f => idea.letter(L, i, f));
    const ks = {
      o: prop(f => LS(f).op, 1, 0), r: prop(f => LS(f).rot, 1, 1),
      p: prop(f => LS(f).pos, 3, 1), a: stat([(L.bb[0] + L.bb[1]) / 2, baseline, 0]),
      s: prop(f => LS(f).scl, 3, 1),
    };
    const sh = L.paths.map(s => ({ ty: "sh", ks: stat({ i: s.i.map(v => v.map(x => round(x, 3))), o: s.o.map(v => v.map(x => round(x, 3))), v: s.v.map(v => v.map(x => round(x, 3))), c: true }), nm: "glyph" }));
    layers.push(base("letter " + "hushy"[i] + " " + (i + 1), ks, [{ ty: "gr", it: [...sh, fill, TR], nm: "glyph" }]));
  });

  for (let n = 0; n < (idea.ghosts || 0); n++) letters.forEach((L, i) => {
    const st = f => idea.ghost(L, i, n, f);
    const ks = { o: prop(f => st(f).op, 1, 0), r: stat(0), p: prop(f => st(f).pos, 3, 1), a: stat([(L.bb[0] + L.bb[1]) / 2, baseline, 0]), s: prop(f => st(f).scl, 3, 1) };
    const sh = L.paths.map(sp => ({ ty: "sh", ks: stat({ i: sp.i.map(v => v.map(x => round(x, 3))), o: sp.o.map(v => v.map(x => round(x, 3))), v: sp.v.map(v => v.map(x => round(x, 3))), c: true }), nm: "glyph" }));
    layers.push(base("echo " + (n + 1) + " letter " + (i + 1), ks, [{ ty: "gr", it: [...sh, fill, TR], nm: "glyph" }]));
  });

  dots.forEach((d, idx) => {
    let S = f => idea.dot(d, idx, f);
    const st = idea.blur ? 2 : 3;
    if (idea.blur) {                           // motion blur: smear each dot along its velocity, thin it out a little
      const raw = S, len = [], dx = [], dy = [], rot = []; let prev = 0;
      for (let f = 0; f <= OP; f++) {
        const p0 = raw(f - 1).pos, p1 = raw(f + 1).pos, vx = (p1[0] - p0[0]) / 2, vy = (p1[1] - p0[1]) / 2, sp = Math.hypot(vx, vy);
        let L = 0, ux = 0, uy = 0;
        if (sp > 2) { let ang = Math.atan2(vy, vx) * 180 / Math.PI; while (ang - prev > 90) ang -= 180; while (ang - prev < -90) ang += 180; prev = ang; L = Math.min(sp * 0.75, 46); ux = vx / sp; uy = vy / sp; }
        len[f] = L; dx[f] = ux; dy[f] = uy; rot[f] = L > 0 ? prev : 0;
      }
      S = f => { const q = raw(f), k = Math.min(Math.max(Math.round(f), 0), OP), L = len[k];
        return { ...q, w: q.w + L, pos: [q.pos[0] - dx[k] * L * 0.3, q.pos[1] - dy[k] * L * 0.3], op: q.op * (1 - 0.25 * Math.min(1, L / 40)), rot: rot[k] }; };
    }
    const ks = {
      o: prop(f => S(f).op, 1, 0, st), r: idea.blur ? prop(f => S(f).rot, 1, 0, st) : stat(0), a: stat([0, 0, 0]),
      p: prop(f => S(f).pos, 3, 1, st),
      s: idea.bars ? stat([100, 100, 100]) : prop(f => { const s = S(f).scl; return Array.isArray(s) ? s : [s, s]; }, 3, 1, st),
    };
    layers.push(base(`dot r${d.ring} #${idx}`, ks, [{ ty: "gr", it: [idea.bars ? { ty: "rc", d: 1, p: stat([0, 0]), s: prop(f => { const q = S(f); return [q.w, q.h]; }, 2, 1, st), r: stat(500), nm: "bar" } : { ty: "el", p: stat([0, 0]), s: stat([d.r * 2, d.r * 2]), d: 1, nm: "dot" }, fill, TR], nm: "dot" }]));
  });

  // expanding "shh" ripples: one big one at the hush, small ones on the voice pulses
  const ripples = idea.ripples();
  ripples.forEach((rp, n) => {
    const life = f => clamp((f - rp.f) / 46);
    const ease = u => 1 - Math.pow(1 - u, 3.2);
    const ks = { o: stat(100), r: stat(0), p: stat([...centerPos, 0]), a: stat([0, 0, 0]), s: stat([100, 100, 100]) };
    const el = { ty: "el", p: stat([0, 0]), s: prop(f => { const d = 30 + rp.size * ease(life(f)); return [d, d]; }, 2, 1), d: 1, nm: "ring" };
    const st = { ty: "st", c: stat(col), o: prop(f => life(f) <= 0 ? 0 : rp.a * (1 - life(f)) ** 1.4, 1, 0), w: prop(f => rp.w * (1 - 0.7 * life(f)), 1, 2), lc: 2, lj: 2, bm: 0, nm: "stroke" };
    layers.push(base("ripple " + (n + 1), ks, [{ ty: "gr", it: [el, st, TR], nm: "ripple" }]));
  });

  return { v: "5.7.0", fr: FR, ip: 0, op: OP, w: W, h: H, nm: name, ddd: 0, assets: [],
    markers: [{ tm: idea.marker, cm: "lockup-formed", dr: 0 }, { tm: OP - 1, cm: "end", dr: 0 }], layers };
}

for (const [key, idea] of Object.entries(IDEAS)) for (const c of ["white", "black"]) {
  const json = JSON.stringify(build(c, "hushy " + key + " " + c, idea));
  writeFileSync(join(here, `${idea.file}-${c}.json`), json);
  if (key === "wave" && c === "white") writeFileSync(join(here, "../../ui/splash", `${idea.file}-${c}.json`), json); // the app bundles these
  console.log(key, c, (json.length / 1024).toFixed(0) + " KB");
}
