// Checks the contrast of the design tokens in ui/tokens.css, in both themes,
// with and without high contrast. Text needs 4.5:1 on every background it can
// sit on; the focus ring and the high contrast outlines need 3:1 (WCAG 2.2,
// 1.4.3 and 1.4.11). Disabled text is only listed: it is for controls that do
// nothing, never for text someone needs to read.
// Run by `npm run build`; `node scripts/contrast.mjs --all` prints every pair.
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../ui/tokens.css", import.meta.url), "utf8").replace(/\/\*[^]*?\*\//g, "");

/** Each rule: its selectors, as the attributes each needs, and its variables. */
const rules = [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)].map(([, selectors, body]) => ({
  selectors: selectors
    .split(",")
    .map((s) => s.trim())
    .filter((s) => s.startsWith(":root"))
    .map((s) => Object.fromEntries([...s.matchAll(/\[([\w-]+)="([^"]*)"\]/g)].map(([, k, v]) => [k, v]))),
  vars: Object.fromEntries([...body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map(([, k, v]) => [k, v.trim()])),
}));

/** The variables for a page with these attributes, by specificity then order. */
function variables(attributes) {
  const found = [];
  rules.forEach((rule, order) => {
    const matching = rule.selectors.filter((need) => Object.entries(need).every(([k, v]) => attributes[k] === v));
    if (!matching.length) return;
    const specificity = Math.max(...matching.map((need) => Object.keys(need).length));
    found.push({ specificity, order, vars: rule.vars });
  });
  found.sort((a, b) => a.specificity - b.specificity || a.order - b.order);
  return Object.assign({}, ...found.map((f) => f.vars));
}

function color(vars, name) {
  let value = vars[name];
  for (let i = 0; value?.startsWith("var("); i++) value = vars[value.slice(4, -1).trim()];
  if (!/^#[0-9a-f]{6}$/i.test(value ?? "")) throw new Error(`${name} is not a color: ${value}`);
  return value;
}

function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function ratio(a, b) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

const BACKGROUNDS = ["--bg-canvas", "--bg-surface", "--bg-raised"];
const CHECKS = [
  ...["--text-primary", "--text-secondary"].flatMap((text) => BACKGROUNDS.map((bg) => [text, bg, 4.5])),
  ["--action-text", "--action-bg", 4.5],
  ...BACKGROUNDS.map((bg) => ["--focus-ring", bg, 3]),
  ...BACKGROUNDS.map((bg) => ["--text-disabled", bg, 0]),
];
const LOOKS = [
  ["dark", { "data-theme": "dark" }],
  ["light", { "data-theme": "light" }],
  ["dark, high contrast", { "data-theme": "dark", "data-contrast": "more" }],
  ["light, high contrast", { "data-theme": "light", "data-contrast": "more" }],
];

/** `base` moved `percent` of the way toward `toward`, as color-mix(in srgb) does. */
function mix(base, toward, percent) {
  const p = percent / 100;
  const channel = (i) => Math.round(parseInt(base.slice(i, i + 2), 16) * (1 - p) + parseInt(toward.slice(i, i + 2), 16) * p);
  return "#" + [1, 3, 5].map((i) => channel(i).toString(16).padStart(2, "0")).join("");
}

const all = process.argv.includes("--all");
let failed = 0;
for (const [name, attributes] of LOOKS) {
  const vars = variables(attributes);
  const checks = [...CHECKS];
  // Hover and press move a control's fill toward its text (ui/app.css), so the
  // text must still pass on the moved fill: text on raised and surface fills,
  // and action text on the inverted fill.
  for (const state of ["--state-hover", "--state-press"]) {
    const percent = parseFloat(vars[state]);
    const hex = (n) => color(vars, n);
    const moved = (bg, toward) => mix(hex(bg), hex(toward), percent);
    const pairs = [];
    for (const bg of ["--bg-raised", "--bg-surface"])
      for (const text of ["--text-primary", "--text-secondary"])
        pairs.push([`${text} on ${bg} ${state.slice(2)}`, hex(text), moved(bg, "--text-primary")]);
    pairs.push([`--action-text on --action-bg ${state.slice(2)}`, hex("--action-text"), moved("--action-bg", "--action-text")]);
    for (const [label, fore, back] of pairs) {
      const value = ratio(fore, back);
      const bad = value < 4.5;
      if (bad) failed++;
      if (all || bad) console.log(`  ${label}: ${value.toFixed(2)}:1 ${bad ? `FAILS, needs 4.5:1 (${name})` : "ok"}`);
    }
  }
  // The outlines high contrast adds to controls, on every background.
  if (attributes["data-contrast"]) checks.push(...BACKGROUNDS.map((bg) => ["--border-strong", bg, 3]));
  if (all) console.log(name);
  for (const [fore, back, needs] of checks) {
    const value = ratio(color(vars, fore), color(vars, back));
    const bad = value < needs;
    if (bad) failed++;
    if (all || bad) {
      const verdict = needs === 0 ? "not for reading" : bad ? `FAILS, needs ${needs}:1` : "ok";
      console.log(`  ${fore} on ${back}: ${value.toFixed(2)}:1 ${verdict}${all ? "" : ` (${name})`}`);
    }
  }
}
if (failed) {
  console.error(`${failed} token pairs have too little contrast`);
  process.exit(1);
}
console.log("contrast: every text token pair is at least 4.5:1 in both themes, with and without high contrast");
