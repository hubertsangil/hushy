import { total, type Filter } from "./curve";
import { duration, glider } from "./glide";
import { play, scrubber } from "./sound";
import { voicePad, type PadCommand } from "./pad";

/** Mirrors the engine's `Band`. */
export type Band = Filter;

export type EqCommand =
  | PadCommand
  | { type: "set_eq_on"; value: boolean }
  | { type: "set_band"; value: { index: number; band: Band } }
  | { type: "reset_band"; value: number };

const KINDS: [Band["kind"], string][] = [
  ["peak", "Peak"],
  ["low_shelf", "Low shelf"],
  ["high_shelf", "High shelf"],
  ["low_pass", "Low-pass"],
  ["high_pass", "High-pass"],
];

/** The graph, in the panel's own pixels: 20 Hz to 20 kHz across, ±12 dB up and down. */
const WIDTH = 928;
const HEIGHT = 216;
const LEFT = 40;
const RIGHT = 912;
const ZERO = 124;
const PER_DB = 5;
const MAX_DB = 12;

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
const round = (value: number, places: number) => Math.round(value * 10 ** places) / 10 ** places;
const xAt = (hz: number) => LEFT + (Math.log10(hz / 20) / 3) * (RIGHT - LEFT);
const hzAt = (x: number) => 20 * 1000 ** ((x - LEFT) / (RIGHT - LEFT));
const yAt = (db: number) => ZERO - db * PER_DB;

/** A pass filter has no gain: its point stays on the middle line. */
const hasGain = ({ kind }: Band) => kind !== "low_pass" && kind !== "high_pass";

const hz = (value: number) =>
  value < 999.5 ? `${Math.round(value)} Hz` : `${(value / 1000).toFixed(1)} kHz`;
const db = (value: number) => `${value > 0 ? "+" : ""}${value.toFixed(1)} dB`;

/** The three values of a band, as the tooltip shows them and takes them typed. */
const FIELDS = [
  { key: "frequency", name: "Frequency", show: (b: Band) => hz(b.frequency), places: 0 },
  { key: "gain_db", name: "Gain", show: (b: Band) => db(b.gain_db), places: 1 },
  { key: "q", name: "Q", show: (b: Band) => `Q ${b.q.toFixed(2)}`, places: 2 },
] as const;

type Key = (typeof FIELDS)[number]["key"];

/** A value brought into the engine's range, as finely as it is shown. */
function fit(key: Key, value: number) {
  if (key === "frequency") return Math.round(clamp(value, 20, 20000));
  if (key === "gain_db") return round(clamp(value, -MAX_DB, MAX_DB), 1);
  return round(clamp(value, 0.1, 10), 2);
}

function grid() {
  const line = (x1: number, y1: number, x2: number, y2: number) =>
    `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"/>`;
  const marks = [50, 100, 200, 500, 1000, 2000, 5000, 10000];
  return `
    <g class="eq-grid">
      ${marks.map((f) => line(xAt(f), 40, xAt(f), 192)).join("")}
      ${[MAX_DB, 0, -MAX_DB].map((g) => line(LEFT, yAt(g), RIGHT, yAt(g))).join("")}
    </g>
    <g class="eq-labels type-caption">
      ${marks.map((f) => `<text x="${xAt(f)}" y="209" text-anchor="middle">${f < 1000 ? f : `${f / 1000}k`}</text>`).join("")}
      ${[MAX_DB, 0, -MAX_DB].map((g) => `<text x="34" y="${yAt(g) + 4}" text-anchor="end">${g > 0 ? "+" : ""}${g}</text>`).join("")}
    </g>`;
}

/** Which of the panel's two views was last open. */
const VIEW = "voice-view";

/**
 * The voice panel, built inside `root`: the voice pad, or under Fine tune a curve
 * with a point per band. Every point sits on the curve. Drag a
 * point, scroll over it for Q, move it with the keys, double-click to reset it,
 * or click a value in the tooltip to type one. The returned function shows the
 * engine's state; `stale` while a change is still on its way to the engine.
 */
export function equalizer(root: HTMLElement, send: (command: EqCommand) => void) {
  root.innerHTML = `
    <header>
      <h2 class="type-subtitle">Voice</h2>
      <div class="eq-views" role="group" aria-label="Voice view">
        <button type="button" class="type-caption" data-view="pad">Pad</button>
        <button type="button" class="type-caption" data-view="fine">Fine tune</button>
      </div>
      <p class="eq-hint type-caption"></p>
      <span class="eq-band type-caption"></span>
      <div class="eq-kinds" role="group" aria-label="Filter type">
        ${KINDS.map(([kind, name]) => `<button type="button" class="type-caption" data-kind="${kind}">${name}</button>`).join("")}
      </div>
      <button type="button" class="toggle" role="switch" aria-label="Voice tone and room"></button>
    </header>
    <div class="pad"></div>
    <div class="eq-fine">
    <svg class="eq-graph" viewBox="0 0 ${WIDTH} ${HEIGHT}" width="${WIDTH}" height="${HEIGHT}" aria-hidden="true">
      ${grid()}
      <clipPath id="eq-clip"><rect x="${LEFT}" y="40" width="${RIGHT - LEFT}" height="156"/></clipPath>
      <path class="eq-curve" clip-path="url(#eq-clip)"/>
    </svg>
    <div class="eq-points"></div>
    <div class="eq-tip type-caption" role="group" aria-label="Band values" hidden>
      ${FIELDS.map((f) => `<button type="button" data-key="${f.key}"></button>`).join("")}
      <input class="type-caption" inputmode="decimal" hidden />
    </div>
    </div>`;
  const find = <T extends Element = HTMLElement>(selector: string) => root.querySelector<T>(selector)!;
  const curve = find<SVGPathElement>(".eq-curve");
  const points = find(".eq-points");
  const tip = find(".eq-tip");
  const input = find<HTMLInputElement>(".eq-tip input");
  const showPad = voicePad(find(".pad"), send);
  const toggle = find<HTMLButtonElement>(".toggle");
  const views = [...root.querySelectorAll<HTMLButtonElement>("[data-view]")];
  const kinds = [...root.querySelectorAll<HTMLButtonElement>("[data-kind]")];
  const values = [...tip.querySelectorAll<HTMLButtonElement>("button")];

  let bands: Band[] = [];
  /** The pad's tone filters, which the curve includes, and the audio's sample rate. */
  let tone: Band[] = [];
  let rate = 48_000;
  let on = true;
  let selected = 2;
  /** The band being dragged, what it has been dragged to and where the pointer last was. */
  let drag: { index: number; x: number; gain: number; fromX: number; fromY: number } | null = null;
  /** The value being typed. */
  let editing: Key | null = null;
  /**
   * A band reset on its way to the engine, with what it was. The engine knows
   * the defaults, so the point glides once its answer arrives.
   */
  let pending: { index: number; from: Band; timer: number } | null = null;
  const glide = glider();
  /** The engine's bands, kept while a reset glides toward them. */
  let latest: Band[] = [];

  const sum = () => total([...bands, ...tone], rate);
  /** A band's point: on the curve at its frequency, or at the edge the curve has left by. */
  const where = (band: Band, gain = sum()) => ({
    x: xAt(band.frequency),
    y: clamp(yAt(gain(band.frequency)), 40, 192),
  });
  /** How many dB the curve moves at a band's own frequency for each dB of its gain. */
  const reach = ({ kind }: Band) => (kind === "peak" ? 1 : 0.5);
  const describe = (band: Band) =>
    FIELDS.filter((f) => f.key !== "gain_db" || hasGain(band)).map((f) => f.show(band));

  function draw() {
    const gain = sum();
    // A sample a pixel, and one at each point so that a narrow peak is not cut short.
    const xs = Array.from({ length: RIGHT - LEFT + 1 }, (_, i) => LEFT + i);
    xs.push(...bands.map((band) => xAt(band.frequency)));
    xs.sort((a, b) => a - b);
    curve.setAttribute(
      "d",
      xs.map((x, i) => `${i ? "L" : "M"}${x.toFixed(2)} ${clamp(yAt(gain(hzAt(x))), -100, 300).toFixed(2)}`).join(""),
    );
    for (const [index, point] of [...points.children].entries()) {
      const band = bands[index];
      const { x, y } = where(band, gain);
      const button = point as HTMLButtonElement;
      button.style.left = `${x}px`;
      button.style.top = `${y}px`;
      button.setAttribute("aria-pressed", String(index === selected));
      const name = KINDS.find(([kind]) => kind === band.kind)![1];
      button.setAttribute(
        "aria-label",
        `Band ${index + 1}, ${name}, ${describe(band).join(", ")}. Arrow keys move it, Page Up and Down set Q`,
      );
    }
    const band = bands[selected];
    find(".eq-band").textContent = `Band ${selected + 1}`;
    for (const button of kinds) {
      button.setAttribute("aria-pressed", String(button.dataset.kind === band.kind));
    }
    for (const [i, { key, name, show }] of FIELDS.entries()) {
      values[i].textContent = show(band);
      values[i].setAttribute("aria-label", `${name}: ${show(band)}. Type a value`);
      values[i].hidden = editing === key || (key === "gain_db" && !hasGain(band));
    }
    tip.hidden = false;
    // Over the point, or under it; never off the panel.
    const { x, y } = where(band);
    tip.style.left = `${clamp(x - tip.offsetWidth / 2, 4, WIDTH - 4 - tip.offsetWidth)}px`;
    // A cut's curve rises from its point, so its values go under, if they fit there.
    const under = y - 47 < 38 || (band.gain_db < 0 && y + 47 <= 196);
    tip.style.top = `${under ? y + 23 : y - 47}px`;
  }

  function select(index: number) {
    if (index === selected) return;
    edit(null);
    selected = index;
    draw();
  }

  /** Ends a reset's glide where it is going, before anything else changes a band. */
  function settle() {
    if (!glide.active) return;
    glide.cancel();
    bands = latest.map((band) => ({ ...band }));
  }

  function change(index: number, next: Partial<Band>) {
    settle();
    const band = { ...bands[index], ...next };
    for (const { key } of FIELDS) band[key] = fit(key, band[key]);
    if (JSON.stringify(band) === JSON.stringify(bands[index])) return;
    bands[index] = band;
    draw();
    send({ type: "set_band", value: { index, band } });
  }

  /** Moves a band to a place across the graph, and to a gain. */
  const scrub = scrubber();
  function move(index: number, x: number, gain: number) {
    scrub((x - LEFT) / (RIGHT - LEFT), 0.7);
    change(index, { frequency: hzAt(x), ...(hasGain(bands[index]) ? { gain_db: gain } : {}) });
  }

  function scaleQ(index: number, notches: number, fine: boolean) {
    const { q } = bands[index];
    const next = fit("q", q * (fine ? 1.02 : 1.15) ** notches);
    // Small values must still move by the last digit shown.
    change(index, { q: next === q ? q + Math.sign(notches) * 0.01 : next });
  }

  function reset(index: number) {
    play("reset");
    settle();
    if (pending) clearTimeout(pending.timer);
    // If the band is already at its default nothing arrives, so this lapses.
    const timer = window.setTimeout(() => (pending = null), 500);
    pending = { index, from: { ...bands[index] }, timer };
    send({ type: "reset_band", value: index });
  }

  /** Moves a band from where it was to where the engine put it, along the curve. */
  function glideBand(index: number, from: Band, to: Band) {
    const share = Math.max(
      Math.abs(xAt(to.frequency) - xAt(from.frequency)) / (RIGHT - LEFT),
      Math.abs(to.gain_db - from.gain_db) / (2 * MAX_DB),
    );
    glide.run(
      duration(share),
      (p) => {
        bands[index] = {
          kind: to.kind,
          // Across the graph the frequency is a log scale, so it moves evenly.
          frequency: from.frequency * (to.frequency / from.frequency) ** p,
          gain_db: from.gain_db + (to.gain_db - from.gain_db) * p,
          q: from.q + (to.q - from.q) * p,
        };
        draw();
      },
      () => {
        bands = latest.map((band) => ({ ...band }));
        draw();
      },
    );
  }

  function addPoint(index: number) {
    const point = document.createElement("button");
    point.type = "button";
    point.className = "eq-point type-caption";
    point.dataset.sound = "off";
    point.textContent = String(index + 1);
    point.addEventListener("focus", () => select(index));
    point.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      point.setPointerCapture(event.pointerId);
      play("grab");
      settle();
      point.focus();
      select(index);
      const { frequency, gain_db } = bands[index];
      drag = { index, x: xAt(frequency), gain: gain_db, fromX: event.clientX, fromY: event.clientY };
    });
    point.addEventListener("pointermove", (event) => {
      if (drag?.index !== index) return;
      // Shift moves a fifth as far as the pointer does.
      const share = event.shiftKey ? 0.2 : 1;
      drag.x = clamp(drag.x + (event.clientX - drag.fromX) * share, LEFT, RIGHT);
      // So that the point keeps up with the pointer, though a shelf's sits halfway up.
      const moved = ((drag.fromY - event.clientY) * share) / (PER_DB * reach(bands[index]));
      drag.gain = clamp(drag.gain + moved, -MAX_DB, MAX_DB);
      drag.fromX = event.clientX;
      drag.fromY = event.clientY;
      move(index, drag.x, drag.gain);
    });
    point.addEventListener("lostpointercapture", () => (drag = null));
    point.addEventListener("dblclick", () => reset(index));
    point.addEventListener("wheel", (event) => {
      event.preventDefault();
      select(index);
      play("step");
      scaleQ(index, -Math.sign(event.deltaY || event.deltaX), event.shiftKey);
    });
    point.addEventListener("keydown", (event) => {
      const { frequency, gain_db } = bands[index];
      const x = xAt(frequency);
      // One press is half a dB, or about a twelfth of an octave.
      const across = event.shiftKey ? 1 : 7;
      const up = event.shiftKey ? 0.1 : 0.5;
      const keys: Record<string, () => void> = {
        ArrowLeft: () => move(index, x - across, gain_db),
        ArrowRight: () => move(index, x + across, gain_db),
        ArrowUp: () => move(index, x, gain_db + up),
        ArrowDown: () => move(index, x, gain_db - up),
        PageUp: () => scaleQ(index, 1, event.shiftKey),
        PageDown: () => scaleQ(index, -1, event.shiftKey),
        Delete: () => reset(index),
      };
      if (!(event.key in keys)) return;
      keys[event.key]();
      event.preventDefault();
    });
    points.append(point);
  }

  function edit(key: Key | null) {
    editing = key;
    input.hidden = key === null;
    if (key !== null) {
      const field = FIELDS.find((f) => f.key === key)!;
      input.style.order = String(FIELDS.indexOf(field));
      input.setAttribute("aria-label", field.name);
      input.value = String(round(bands[selected][key], field.places));
    }
    for (const [i, value] of values.entries()) value.style.order = String(i);
    draw();
  }

  function apply() {
    const key = editing;
    if (key === null) return;
    // A comma is a decimal point in many places.
    let typed = parseFloat(input.value.replace(",", ".").replace("−", "-"));
    if (key === "frequency" && /k/i.test(input.value)) typed *= 1000;
    edit(null);
    if (Number.isFinite(typed)) {
      play("confirm");
      change(selected, { [key]: typed });
    } else {
      play("deny");
    }
  }

  for (const value of values) {
    value.addEventListener("click", () => {
      edit(value.dataset.key as Key);
      input.select();
      input.focus();
    });
  }
  input.addEventListener("blur", apply);
  input.addEventListener("keydown", (event) => {
    const key = editing;
    if (event.key === "Enter") apply();
    else if (event.key === "Escape") edit(null);
    else return;
    event.preventDefault();
    values.find((v) => v.dataset.key === key)?.focus();
  });
  for (const button of kinds) {
    button.addEventListener("click", () => {
      if (bands.length) change(selected, { kind: button.dataset.kind as Band["kind"] });
    });
  }
  function showView(fine: boolean) {
    root.classList.toggle("fine", fine);
    for (const view of views) {
      view.setAttribute("aria-pressed", String((view.dataset.view === "fine") === fine));
    }
    find(".eq-hint").textContent = fine
      ? "Scroll for Q. Double-click resets."
      : "Drag the circle: right is brighter, up adds room.";
    localStorage.setItem(VIEW, fine ? "fine" : "pad");
    if (fine && bands.length) draw();
  }
  for (const view of views) {
    view.addEventListener("click", () => showView(view.dataset.view === "fine"));
  }
  showView(localStorage.getItem(VIEW) === "fine");
  toggle.addEventListener("click", () => send({ type: "set_eq_on", value: !on }));
  // The tooltip is placed by its width, which a hidden view does not have.
  new ResizeObserver(() => bands.length && draw()).observe(root);

  return (state: { eq_on: boolean; eq: Band[]; tone_eq: Band[]; rate: number } & Parameters<typeof showPad>[0], stale: boolean) => {
    showPad(state, stale);
    on = state.eq_on;
    toggle.setAttribute("aria-checked", String(on));
    root.classList.toggle("off", !on);
    tone = state.tone_eq;
    rate = state.rate;
    // Not while it is being dragged: the engine's answer trails the pointer.
    if (stale || drag) {
      if (bands.length) draw();
      return;
    }
    const incoming = state.eq.map((band) => ({
      kind: band.kind,
      frequency: fit("frequency", band.frequency),
      gain_db: fit("gain_db", band.gain_db),
      q: fit("q", band.q),
    }));
    latest = incoming;
    // A reset in the middle of its glide: the point keeps going.
    if (glide.active) {
      draw();
      return;
    }
    const answered = pending && incoming[pending.index];
    if (pending && answered && JSON.stringify(answered) !== JSON.stringify(pending.from)) {
      const { index, from, timer } = pending;
      clearTimeout(timer);
      pending = null;
      bands = incoming.map((band) => ({ ...band }));
      bands[index] = { ...from };
      while (points.children.length < bands.length) addPoint(points.children.length);
      glideBand(index, from, incoming[index]);
      return;
    }
    bands = incoming.map((band) => ({ ...band }));
    while (points.children.length < bands.length) addPoint(points.children.length);
    draw();
  };
}
