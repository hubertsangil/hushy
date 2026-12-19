// Builds the Lottie animations for the website (site/public/lottie/*.json).
// Run: node brand/motion/site/build-site-lotties.mjs
//
// Everything is drawn in white from the dots of the mic mesh. The page paints
// the white with the theme's text color (site.css), as the app does for its
// splash. Opacity, not color, shows what is dim.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const OUT = join(here, "../../../site/public/lottie");
mkdirSync(OUT, { recursive: true });
const FR = 30;

// ---------- the mesh, from the shipped symbol ----------
const svg = readFileSync(join(here, "../../kit/svg/symbol-full-white.svg"), "utf8");
const mesh = [...svg.matchAll(/<circle cx="([\d.]+)" cy="([\d.]+)" r="([\d.]+)"/g)].map((m) => ({ x: +m[1] - 128, y: +m[2] - 128, r: +m[3] }));
for (const d of mesh) {
  const rr = Math.round(d.y / 29.44);
  const q = Math.round((d.x - 17 * rr) / 34);
  d.ring = Math.max(Math.abs(rr), Math.abs(q), Math.abs(q + rr));
}

// ---------- a small Lottie writer ----------
const r2 = (v) => Math.round(v * 100) / 100;
const fixed = (k) => ({ a: 0, k });
/** Keyframes [[frame, value], ...] with ease-out between them. `hold` jumps instead. */
const anim = (keys, { hold = false, spring = false } = {}) => {
  const dims = Array.isArray(keys[0][1]) ? keys[0][1].length : 1;
  const arr = (v) => Array(dims).fill(v);
  return {
    a: 1,
    k: keys.map(([t, v], n) => {
      const s = Array.isArray(v) ? v.map(r2) : [r2(v)];
      const key = { t, s };
      if (n < keys.length - 1) {
        if (hold) key.h = 1;
        else if (spring) { key.o = { x: arr(0.34), y: arr(1.56) }; key.i = { x: arr(0.64), y: arr(1) }; } // eases out past the end, then settles
        else { key.i = { x: arr(0.32), y: arr(1) }; key.o = { x: arr(0.23), y: arr(1) }; }
      }
      return key;
    }),
  };
};
const WHITE = { a: 0, k: [1, 1, 1, 1] };
const tr = () => ({ ty: "tr", p: fixed([0, 0]), a: fixed([0, 0]), s: fixed([100, 100]), r: fixed(0), o: fixed(100), sk: fixed(0), sa: fixed(0) });
const fill = () => ({ ty: "fl", c: WHITE, o: fixed(100), r: 1 });
const stroke = (w = 3) => ({ ty: "st", c: WHITE, o: fixed(100), w: fixed(w), lc: 2, lj: 2 });
const ellipse = (d) => ({ ty: "gr", it: [{ ty: "el", p: fixed([0, 0]), s: fixed([d, d]) }, fill(), tr()] });
const rect = (w, h, radius = 0) => ({ ty: "gr", it: [{ ty: "rc", p: fixed([0, 0]), s: fixed([w, h]), r: fixed(radius) }, fill(), tr()] });
const ring = (d, w = 3) => ({ ty: "gr", it: [{ ty: "el", p: fixed([0, 0]), s: fixed([d, d]) }, stroke(w), tr()] });
/** A filled rectangle whose size and centre can move, so a bar can grow from its left edge. */
const rectA = (size, pos, radius = 0) => ({ ty: "gr", it: [{ ty: "rc", p: pos, s: size, r: typeof radius === "number" ? fixed(radius) : radius }, fill(), tr()] });
const box = (w, h, radius) => ({ ty: "gr", it: [{ ty: "rc", p: fixed([0, 0]), s: fixed([w, h]), r: fixed(radius) }, stroke(), tr()] });
const poly = (pts, closed = false) => ({
  ty: "gr",
  it: [{ ty: "sh", ks: fixed({ i: pts.map(() => [0, 0]), o: pts.map(() => [0, 0]), v: pts, c: closed }) }, stroke(), tr()],
});

/** One layer. `ks` takes any of p (position), s (scale %), o (opacity %), r (rotation). */
function layer(nm, shapes, ks = {}) {
  return {
    ddd: 0, ty: 4, nm, sr: 1, ao: 0, bm: 0, ip: 0, op: 9999, st: 0,
    ks: { o: ks.o ?? fixed(100), r: ks.r ?? fixed(0), p: ks.p ?? fixed([0, 0]), a: fixed([0, 0]), s: ks.s ?? fixed([100, 100]) },
    shapes,
  };
}
function write(name, w, h, op, layers) {
  layers.forEach((l, i) => { l.ind = i + 1; l.op = op; });
  const json = { v: "5.7.0", fr: FR, ip: 0, op, w, h, nm: name, ddd: 0, assets: [], layers };
  const text = JSON.stringify(json);
  writeFileSync(join(OUT, `${name}.json`), text);
  console.log(`${name}.json  ${(text.length / 1024).toFixed(1)} KB`);
}
/** Scale keyframes that keep their start value at the first and last frame, so the loop has no jump. */
const pulse = (at, peak, len = 14, base = 100) => anim([[0, [base, base]], [Math.max(1, at), [base, base]], [at + 6, [peak, peak]], [at + len, [base, base]]], { spring: true });
/** A trim-path line that draws from its start to its end. */
const drawn = (pts, endKeys, w = 3) => ({
  ty: "gr",
  it: [{ ty: "sh", ks: fixed({ i: pts.map(() => [0, 0]), o: pts.map(() => [0, 0]), v: pts, c: false }) }, { ty: "tm", s: fixed(0), e: anim(endKeys), o: fixed(0), m: 1 }, stroke(w), tr()],
});


const hold = (keys) => keys; // reads better at the call sites: states, then frames
const MS = 1; // mesh scale helper below

// ================= 1. noise: a noisy mic, then Hushy clears it =================
{
  const W = 448, H = 200, OP = 150, CX = 224, CY = 100;
  const layers = [];
  const ms = 150 / 256;
  const specks = [];
  for (let i = 0; i < 16; i++) {
    const a = (i / 16) * Math.PI * 2 + 0.3, rad = 92 + (i % 3) * 36;
    specks.push([CX + Math.cos(a) * rad * 1.55, CY + Math.sin(a) * rad * 0.62, 5 + (i % 3) * 2]);
  }
  specks.forEach(([x, y, d], i) => {
    const wob = (k) => [x + Math.sin(i * 2 + k) * 7, y + Math.cos(i * 3 + k) * 7];
    const out = 34 + i * 2; // each speck goes in its own time
    layers.push(layer(`speck ${i}`, [ellipse(d)], {
      p: anim([[0, wob(0)], [12, wob(1)], [24, wob(2)], [out, wob(3)], [out + 14, [x + (x - CX) * 0.25, y + (y - CY) * 0.4]], [122, [x, y]], [OP, wob(0)]]),
      o: anim([[0, 70], [out, 70], [out + 12, 0], [124, 0], [144, 70], [OP, 70]]),
    }));
  });
  mesh.forEach((d, i) => layers.push(layer(`dot ${i}`, [ellipse(d.r * 2 * ms)], {
    p: fixed([CX + d.x * ms, CY + d.y * ms]),
    o: anim([[0, 35], [34 + d.ring * 3, 35], [40 + d.ring * 3, 100], [120, 100], [132, 35], [OP, 35]]),
    s: pulse(34 + d.ring * 3, 100 + [16, 11, 7, 4][d.ring]),
  })));
  write("noise", W, H, OP, layers.reverse());
}

// ================= 2. pad: the handle springs from warm to bright to room =================
{
  const W = 448, H = 200, OP = 144, COLS = 14, ROWS = 5, DX = 28, DY = 34, X0 = 42, Y0 = 32;
  const path = [[6.5, 3], [1, 2], [12, 2], [6.5, 0], [6.5, 3]];
  const times = [0, 36, 72, 108, 144];
  const layers = [];
  for (let c = 0; c < COLS; c++) for (let r = 0; r < ROWS; r++) {
    const d = path.map(([hx, hy]) => 8 + 15 * Math.exp(-(((c - hx) * 1.0) ** 2 + ((r - hy) * 1.25) ** 2) / 4));
    const o = path.map(([hx, hy]) => (Math.hypot(c - hx, (r - hy) * 1.25) < 2 ? 100 : 40));
    layers.push(layer(`dot ${c}-${r}`, [ellipse(1)], {
      p: fixed([X0 + c * DX, Y0 + r * DY]),
      s: anim(times.map((t, i) => [t, [d[i] * 100, d[i] * 100]]), { spring: true }),
      o: anim(times.map((t, i) => [t, o[i]])),
    }));
  }
  layers.push(layer("neutral", [ring(26)], { p: fixed([X0 + 6.5 * DX, Y0 + 3 * DY]), o: fixed(35) }));
  layers.push(layer("handle", [ellipse(34)], { p: anim(times.map((t, i) => [t, [X0 + path[i][0] * DX, Y0 + path[i][1] * DY]]), { spring: true }) }));
  write("pad", W, H, OP, layers.reverse());
}

// ================= 3. presets: the list opens, a new preset is picked =================
{
  const W = 448, H = 200, OP = 150, CX = 224;
  const layers = [];
  const rows = [[CX, 104], [CX, 134], [CX, 164]];
  const slide = (y, from, to) => anim([[0, [CX, y - 12]], [from, [CX, y - 12]], [from + 10, [CX, y]], [to, [CX, y]], [to + 8, [CX, y - 12]], [OP, [CX, y - 12]]], { spring: true });
  const fade = (from, to) => anim([[0, 0], [from, 0], [from + 6, 100], [to, 100], [to + 6, 0], [OP, 0]]);
  layers.push(layer("pill", [box(300, 52, 26)], { p: fixed([CX, 40]), s: anim([[0, [100, 100]], [78, [100, 100]], [82, [96, 96]], [90, [100, 100]], [OP, [100, 100]]], { spring: true }) }));
  layers.push(layer("chevron", [poly([[-6, -3], [0, 3], [6, -3]])], { p: fixed([CX + 118, 40]), r: anim([[0, 0], [18, 0], [28, 180], [86, 180], [96, 0], [OP, 0]]) }));
  // the pill's label: short, then longer when a new preset is picked
  layers.push(layer("pill label", [rectA(anim([[0, [84, 8]], [88, [84, 8]], [100, [132, 8]], [130, [132, 8]], [142, [84, 8]], [OP, [84, 8]]], { spring: true }), anim([[0, [CX - 108 + 42, 40]], [88, [CX - 108 + 42, 40]], [100, [CX - 108 + 66, 40]], [130, [CX - 108 + 66, 40]], [142, [CX - 108 + 42, 40]], [OP, [CX - 108 + 42, 40]]], { spring: true }), 4)], {}));
  layers.push(layer("list", [box(300, 108, 18)], { p: slide(134, 22, 84), o: fade(22, 84) }));
  layers.push(layer("highlight", [rect(276, 30, 10)], { p: anim([[0, [CX, 104]], [46, [CX, 104]], [56, [CX, 134]], [66, [CX, 134]], [76, [CX, 164]], [OP, [CX, 164]]], { spring: true }), o: anim([[0, 0], [28, 0], [34, 18], [84, 18], [90, 0], [OP, 0]]) }));
  rows.forEach(([x, y], i) => layers.push(layer(`row ${i}`, [rect([70, 100, 84][i], 8, 4)], { p: slide(y, 24 + i * 3, 84), o: fade(24 + i * 3, 84) })));
  write("presets", W, H, OP, layers.reverse());
}

// ================= 4. clip: record, a wave grows, play it back =================
{
  const W = 448, H = 200, OP = 150, N = 30;
  const layers = [];
  layers.push(layer("record ring", [ring(52)], { p: fixed([60, 100]) }));
  layers.push(layer("record", [rectA(fixed([24, 24]), fixed([0, 0]), anim([[0, 12], [10, 12], [18, 5], [70, 5], [78, 12], [OP, 12]]))], { p: fixed([60, 100]), s: anim([[0, [100, 100]], [10, [100, 100]], [14, [84, 84]], [20, [100, 100]], [OP, [100, 100]]], { spring: true }) }));
  for (let i = 0; i < N; i++) {
    const h = 16 + 96 * Math.abs(Math.sin(i * 0.55) * Math.sin(i * 0.17 + 1)) + 8;
    const grow = 16 + i * 1.8, pass = 84 + i * 1.6;
    layers.push(layer(`bar ${i}`, [rect(6, h, 3)], {
      p: fixed([128 + i * 10.5, 100]),
      s: anim([[0, [100, 0]], [grow, [100, 0]], [grow + 8, [100, 100]], [138, [100, 100]], [146, [100, 0]], [OP, [100, 0]]], { spring: true }),
      o: anim([[0, 40], [pass, 40], [pass + 2, 100], [136, 100], [OP, 40]]),
    }));
  }
  layers.push(layer("playhead", [rect(3, 132, 2)], {
    p: anim([[0, [122, 100]], [82, [122, 100]], [136, [440, 100]], [OP, [440, 100]]]),
    o: anim([[0, 0], [80, 0], [84, 100], [134, 100], [140, 0], [OP, 0]]),
  }));
  write("clip", W, H, OP, layers.reverse());
}

// ================= 5. hotkeys: three keys, the mesh is muted, again, it is back =================
{
  const W = 448, H = 200, OP = 150, KY = 62;
  const caps = [{ x: 96, glyph: [[-9, 5], [0, -6], [9, 5]], at: 10 }, { x: 224, glyph: [[-10, -7], [-3, -7], [4, 7], [10, 7]], extra: [[4, -7], [10, -7]], at: 20 }, { x: 352, glyph: [[-8, 8], [-8, -8], [8, 8], [8, -8]], at: 30 }];
  const layers = [];
  caps.forEach((k, i) => {
    const down = (v) => anim([[0, v], [k.at, v], [k.at + 5, [v[0], v[1] + 6]], [66, [v[0], v[1] + 6]], [74, v], [OP, v]], { spring: true });
    layers.push(layer(`cap ${i}`, [box(104, 76, 14)], { p: down([k.x, KY]) }));
    layers.push(layer(`cap fill ${i}`, [rect(104, 76, 14)], { p: down([k.x, KY]), o: anim([[0, 0], [k.at, 0], [k.at + 5, 16], [66, 16], [74, 0], [OP, 0]]) }));
    const g = [poly(k.glyph)]; if (k.extra) g.push(poly(k.extra));
    layers.push(layer(`glyph ${i}`, g, { p: down([k.x, KY]) }));
  });
  const ms = 60 / 256;
  mesh.forEach((d, i) => layers.push(layer(`dot ${i}`, [ellipse(d.r * 2 * ms)], {
    p: fixed([224 + d.x * ms, 152 + d.y * ms]),
    o: anim([[0, 100], [38, 100], [46, 30], [100, 30], [110, 100], [OP, 100]]),
  })));
  layers.push({ ...layer("slash", [drawn([[-34, 34], [34, -34]], [[0, 0], [38, 0], [46, 100], [100, 100], [108, 0], [OP, 0]], 5)], { p: fixed([224, 152]) }) });
  // the key that is pressed a second time
  layers.push(layer("again", [rect(104, 76, 14)], { p: anim([[0, [352, KY]], [96, [352, KY]], [101, [352, KY + 6]], [108, [352, KY]], [OP, [352, KY]]], { spring: true }), o: anim([[0, 0], [96, 0], [101, 20], [108, 0], [OP, 0]]) }));
  write("hotkeys", W, H, OP, layers.reverse());
}

// ================= 6. private: the voice stops at the lock =================
{
  const W = 448, H = 200, OP = 120;
  const layers = [];
  layers.push(layer("computer", [box(224, 148, 18)], { p: fixed([128, 100]) }));
  const ms = 84 / 256;
  mesh.forEach((d, i) => layers.push(layer(`dot ${i}`, [ellipse(d.r * 2 * ms)], { p: fixed([104 + d.x * ms, 100 + d.y * ms]) })));
  // the lock sits on the edge of the window
  layers.push(layer("lock body", [rect(34, 26, 6)], { p: fixed([240, 106]), s: anim([[0, [100, 100]], [30, [100, 100]], [34, [118, 118]], [44, [100, 100]], [70, [100, 100]], [74, [118, 118]], [84, [100, 100]], [OP, [100, 100]]], { spring: true }) }));
  layers.push(layer("lock shackle", [poly([[-9, 0], [-9, -12], [-4, -17], [4, -17], [9, -12], [9, 0]])], { p: fixed([240, 94]) }));
  // the other place: dim, out of reach
  layers.push(layer("elsewhere", [box(112, 84, 14)], { p: fixed([380, 100]), o: fixed(25) }));
  [[-22, 0], [0, 0], [22, 0], [-11, 18], [11, 18], [-11, -18], [11, -18]].forEach(([dx, dy], i) => layers.push(layer(`elsewhere dot ${i}`, [ellipse(9)], { p: fixed([380 + dx, 100 + dy]), o: fixed(25) })));
  for (let k = 0; k < 5; k++) {
    const t0 = k * 18, y = 100 + [-22, 0, 22, -11, 11][k];
    layers.push(layer(`voice ${k}`, [ellipse(8)], {
      p: anim([[0, [150, y]], [t0, [150, y]], [t0 + 26, [226, y]], [OP, [226, y]]]),
      o: anim([[0, 0], [t0, 0], [t0 + 4, 100], [t0 + 22, 100], [t0 + 30, 0], [OP, 0]]),
    }));
  }
  write("private", W, H, OP, layers.reverse());
}

// ================= 7. how it works: the signal path, in three steps =================
{
  const W = 1280, H = 400, OP = 180; // 60 frames a step
  const X = [170, 490, 810, 1110], CY = 150, HALF = [60, 100, 112, 80];
  const layers = [];
  const lit = (from, base = 30) => anim([[0, base], [Math.max(from - 1, 0), base], [from + 8, 100], [OP, 100]]);
  const first = [0, 60, 60, 120];
  // step 1: the microphone, seven dots that move with a voice
  [[0, 0], [-36, 0], [36, 0], [-18, 31], [18, 31], [-18, -31], [18, -31]].forEach(([dx, dy], i) => layers.push(layer(`mic ${i}`, [ellipse(i === 0 ? 26 : 20)], {
    p: fixed([X[0] + dx, CY + dy]),
    s: anim([[0, [100, 100]], [4 + i * 2, [100, 100]], [14 + i * 2, [140, 140]], [28 + i * 2, [100, 100]], [38 + i * 2, [132, 132]], [52 + i * 2, [100, 100]], [OP, [100, 100]]], { spring: true }),
  })));
  // step 2: Hushy, the mesh lights from the centre out, and the cable appears
  const hs = 200 / 256;
  mesh.forEach((d, i) => layers.push(layer(`hushy ${i}`, [ellipse(d.r * 2 * hs)], {
    p: fixed([X[1] + d.x * hs, CY + d.y * hs]),
    o: lit(first[1] + d.ring * 3),
    s: anim([[0, [100, 100]], [first[1] + d.ring * 3, [100, 100]], [first[1] + 8 + d.ring * 3, [100 + [12, 8, 5, 3][d.ring], 100 + [12, 8, 5, 3][d.ring]]], [first[1] + 24 + d.ring * 3, [100, 100]], [OP, [100, 100]]], { spring: true }),
  })));
  layers.push(layer("cable", [box(224, 76, 38)], { p: fixed([X[2], CY]), o: lit(first[2] + 6) }));
  for (let k = 0; k < 6; k++) layers.push(layer(`cable dot ${k}`, [ellipse(12)], { p: fixed([X[2] - 75 + k * 30, CY]), o: lit(first[2] + 10 + k * 2) }));
  // step 3: the apps
  [[-42, -34], [42, -34], [0, 34]].forEach(([dx, dy], i) => {
    layers.push(layer(`app ${i}`, [box(72, 64, 12)], { p: fixed([X[3] + dx, CY + dy]), o: lit(first[3] + i * 4) }));
    layers.push(layer(`app dot ${i}`, [ellipse(14)], { p: fixed([X[3] + dx, CY + dy]), o: lit(first[3] + i * 4) }));
  });
  // the links between them: dots light one after another as the step arrives, then keep flowing
  [[0, 24], [1, 72], [2, 126]].forEach(([c, from]) => {
    const a = X[c] + HALF[c] + 26, b = X[c + 1] - HALF[c + 1] - 26, n = 6;
    for (let k = 0; k < n; k++) layers.push(layer(`link ${c}-${k}`, [ellipse(9)], {
      p: fixed([a + ((b - a) / (n - 1)) * k, CY]),
      o: anim([[0, 30], [from + k * 3, 30], [from + k * 3 + 4, 100], [from + k * 3 + 14, 60], [OP, 60]]),
      s: anim([[0, [100, 100]], [from + k * 3, [100, 100]], [from + k * 3 + 6, [150, 150]], [from + k * 3 + 16, [100, 100]], [OP, [100, 100]]], { spring: true }),
    }));
  });
  write("how", W, H, OP, layers.reverse());
}
