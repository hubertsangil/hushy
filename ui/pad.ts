import { duration, glider } from "./glide";
import { play } from "./sound";

export type PadCommand =
  | { type: "set_tone" | "set_room"; value: number }
  | { type: "set_compare"; value: boolean };

/** The pad, in its own pixels, and where its circle can go. */
const WIDTH = 496;
const HEIGHT = 160;
const CENTER = 248;
const REACH = 232;
const DRY = 146;
const FULL = 14;
/** The curve preview: 160 wide, 2 px a dB around its middle. */
const CURVE_WIDTH = 160;
const CURVE_HEIGHT = 48;
const PER_DB = 2;

const SPOTS = [
  { name: "Natural", tone: 0, room: 0 },
  { name: "Warm", tone: -50, room: 0 },
  { name: "Clear", tone: 50, room: 0 },
  { name: "Studio", tone: -25, room: 35 },
];

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
/** The dots' grid, as drawn: 24 columns 20.17 apart from x 16, 7 rows 22 apart from y 14. */
const dotColumn = (x: number) => clamp(Math.round((x - 16) / 20.17), 0, 23);
const dotRow = (y: number) => clamp(Math.round((y - 14) / 22), 0, 6);
const SPOT_SOUNDS = ["spot-natural", "spot-warm", "spot-clear", "spot-studio"];
const xAt = (tone: number) => CENTER + (tone / 100) * REACH;
const yAt = (room: number) => DRY - (room / 100) * (DRY - FULL);
const showTone = (tone: number) =>
  tone === 0 ? "Neutral" : tone > 0 ? `+${tone} bright` : `${tone} warm`;

/** The two values as a sentence. */
function describe(tone: number, room: number) {
  const color = Math.abs(tone) < 10 ? "" : tone > 0 ? "brighter" : "warmer";
  const space = room < 1 ? "" : room < 50 ? "a little room" : "a big room";
  const toned = color && (Math.abs(tone) < 50 ? `a little ${color}` : color);
  const said = [toned, space].filter(Boolean).join(", ") || "natural";
  return said[0].toUpperCase() + said.slice(1);
}

/** Dots on a 24 by 7 grid, leaving room for the words on the pad. */
function dots() {
  const clear = [
    [4, 68, 44, 92],
    [446, 68, 492, 92],
    [216, 2, 280, 20],
    [234, 136, 312, 156],
  ];
  const all: [number, number][] = [];
  for (let i = 0; i < 24; i++) {
    for (let j = 0; j < 7; j++) {
      const [x, y] = [16 + i * 20.17, 14 + j * 22];
      if (!clear.some(([l, t, r, b]) => x > l && x < r && y > t && y < b)) all.push([x, y]);
    }
  }
  return all;
}

/**
 * The voice pad, built inside `root`: a circle to drag (across for tone, up for
 * room), its result in words and values, four spots, a preview of the tone curve,
 * and buttons to compare and reset. The returned function shows the engine's
 * state; `stale` while a change is still on its way to the engine.
 */
export function voicePad(root: HTMLElement, send: (command: PadCommand) => void) {
  const grid = dots();
  root.innerHTML = `
    <div class="pad-area" data-sound="off">
      <svg viewBox="0 0 ${WIDTH} ${HEIGHT}" width="${WIDTH}" height="${HEIGHT}" aria-hidden="true">
        ${grid.map(([x, y]) => `<circle cx="${x.toFixed(1)}" cy="${y}" r="1"/>`).join("")}
        <circle class="pad-neutral" cx="${CENTER}" cy="${DRY}" r="7"/>
        <g class="pad-words type-caption">
          <text x="10" y="84">Warm</text>
          <text x="486" y="84" text-anchor="end">Bright</text>
          <text x="${CENTER}" y="16" text-anchor="middle">More room</text>
          <text x="262" y="150">Neutral</text>
        </g>
      </svg>
      <button type="button" class="pad-thumb"></button>
    </div>
    <p class="pad-said type-subtitle" aria-live="polite"></p>
    <div class="pad-fields">
      ${["Tone", "Room"]
        .map(
          (name) => `<label class="pad-field type-caption"><span>${name}</span>
            <input class="type-caption" data-name="${name}" inputmode="text" autocomplete="off"/></label>`,
        )
        .join("")}
    </div>
    <div class="pad-spots" data-sound="off">
      ${SPOTS.map((s) => `<button type="button" class="button type-label">${s.name}</button>`).join("")}
    </div>
    <svg class="pad-curve" viewBox="0 0 ${CURVE_WIDTH} ${CURVE_HEIGHT}" width="${CURVE_WIDTH}" height="${CURVE_HEIGHT}" aria-hidden="true"><path/></svg>
    <button type="button" class="button pad-compare type-label" aria-pressed="false" data-sound="off">Hold to compare</button>
    <button type="button" class="button pad-reset type-label" data-sound="off">Reset</button>`;
  const find = <T extends Element = HTMLElement>(selector: string) => root.querySelector<T>(selector)!;
  const area = find(".pad-area");
  const thumb = find<HTMLButtonElement>(".pad-thumb");
  const circles = [...root.querySelectorAll<SVGCircleElement>(".pad-area circle:not(.pad-neutral)")];
  const curve = find<SVGPathElement>(".pad-curve path");
  const said = find(".pad-said");
  const [toneField, roomField] = root.querySelectorAll<HTMLInputElement>(".pad-field input");
  const spots = [...root.querySelectorAll<HTMLButtonElement>(".pad-spots button")];
  const compare = find<HTMLButtonElement>(".pad-compare");

  let tone = 0;
  let room = 0;
  /** What is drawn: the same, except while a reset glides to it. */
  let shownTone = 0;
  let shownRoom = 0;
  const glide = glider();
  /** Where the circle is being dragged to, and where the pointer last was. */
  let drag: { x: number; y: number; fromX: number; fromY: number } | null = null;
  let comparing = false;
  /** The dot the circle last passed over, and when it last sounded. */
  let cell = -1;
  let lastSound = 0;

  /** The sounds of a drag: a dot passed, the Neutral line crossed, an edge reached. */
  function cue(before: [number, number], after: [number, number]) {
    const [[t0, r0], [t1, r1]] = [before, after];
    const crossed = (a: number, b: number) => a !== b && ((a < 0 && b >= 0) || (a > 0 && b <= 0));
    if (crossed(t0, t1) || (r0 > 0 && r1 === 0)) return play("detent");
    const edge = (t1 === 100 && t0 !== 100) || (t1 === -100 && t0 !== -100) || (r1 === 100 && r0 !== 100);
    if (edge) return play("edge");
    const [x, y] = [xAt(t1), yAt(r1)];
    const next = dotRow(y) * 24 + dotColumn(x);
    const now = performance.now();
    if (next === cell || now - lastSound < 18) return;
    cell = next;
    lastSound = now;
    // Higher on the pad is a little louder: more room, more to hear.
    play(`dot-${String(dotColumn(x)).padStart(2, "0")}`, 0.75 + 0.25 * (r1 / 100));
  }

  function draw() {
    const [x, y] = [xAt(shownTone), yAt(shownRoom)];
    thumb.style.left = `${x}px`;
    thumb.style.top = `${y}px`;
    thumb.setAttribute(
      "aria-label",
      `Voice pad: tone ${showTone(tone)}, room ${room}%. Arrow keys move it, Delete resets`,
    );
    // The mesh swells around the circle.
    for (const [i, circle] of circles.entries()) {
      const near = Math.max(0, 1 - Math.hypot(grid[i][0] - x, grid[i][1] - y) / 80);
      circle.setAttribute("r", (1 + near * 2.5).toFixed(2));
      circle.classList.toggle("near", near > 0.15);
    }
    // Not over what is being typed.
    const [t, r] = [Math.round(shownTone), Math.round(shownRoom)];
    if (document.activeElement !== toneField) toneField.value = showTone(t);
    if (document.activeElement !== roomField) roomField.value = `${r}%`;
    const sentence = describe(t, r);
    if (said.textContent !== sentence) said.textContent = sentence;
    for (const [i, spot] of spots.entries()) {
      const here = SPOTS[i].tone === tone && SPOTS[i].room === room;
      spot.setAttribute("aria-pressed", String(here));
      spot.classList.toggle("primary", here);
    }
  }

  /**
   * Sends a new tone and room. The engine gets them at once; with `travel` (a
   * reset, a spot) the circle glides there on a straight path, the mesh and the
   * values following it. Anything else lands where the pointer or key put it.
   */
  function set(nextTone: number, nextRoom: number, travel = false) {
    const [t, r] = [Math.round(clamp(nextTone, -100, 100)), Math.round(clamp(nextRoom, 0, 100))];
    const [moved, spaced] = [t !== tone, r !== room];
    if (!moved && !spaced) return;
    const [fromTone, fromRoom] = [shownTone, shownRoom];
    const [wasTone, wasRoom] = [tone, room];
    tone = t;
    room = r;
    if (travel) {
      const reach = Math.max(Math.abs(t - fromTone) / 200, Math.abs(r - fromRoom) / 100);
      glide.run(duration(reach), (p) => {
        shownTone = fromTone + (t - fromTone) * p;
        shownRoom = fromRoom + (r - fromRoom) * p;
        draw();
      });
    } else {
      glide.cancel();
      [shownTone, shownRoom] = [t, r];
      draw();
    }
    if (drag && !travel) cue([wasTone, wasRoom], [t, r]);
    if (moved) send({ type: "set_tone", value: t });
    if (spaced) send({ type: "set_room", value: r });
  }

  const reset = () => {
    if (tone !== 0 || room !== 0) play("reset");
    set(0, 0, true);
  };

  const moveTo = (x: number, y: number) =>
    set(((x - CENTER) / REACH) * 100, ((DRY - y) / (DRY - FULL)) * 100);

  area.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    area.setPointerCapture(event.pointerId);
    thumb.focus();
    // A new press takes over from a reset still on its way.
    if (glide.active) {
      glide.cancel();
      [shownTone, shownRoom] = [tone, room];
      draw();
    }
    thumb.classList.add("dragging");
    const box = area.getBoundingClientRect();
    // A press on the circle holds it where it is; anywhere else, it comes there.
    const held = event.target === thumb;
    const x = held ? xAt(tone) : event.clientX - box.left;
    const y = held ? yAt(room) : event.clientY - box.top;
    drag = { x, y, fromX: event.clientX, fromY: event.clientY };
    if (!held) moveTo(x, y);
  });
  area.addEventListener("pointermove", (event) => {
    if (!drag) return;
    // Shift moves a fifth as far as the pointer does.
    const share = event.shiftKey ? 0.2 : 1;
    drag.x = clamp(drag.x + (event.clientX - drag.fromX) * share, xAt(-100), xAt(100));
    drag.y = clamp(drag.y + (event.clientY - drag.fromY) * share, FULL, DRY);
    drag.fromX = event.clientX;
    drag.fromY = event.clientY;
    moveTo(drag.x, drag.y);
  });
  const release = () => {
    drag = null;
    thumb.classList.remove("dragging");
  };
  for (const end of ["lostpointercapture", "pointerup", "pointercancel"]) area.addEventListener(end, release);
  area.addEventListener("dblclick", reset);
  thumb.addEventListener("keydown", (event) => {
    const step = event.shiftKey ? 1 : 5;
    const keys: Record<string, () => void> = {
      ArrowLeft: () => set(tone - step, room),
      ArrowRight: () => set(tone + step, room),
      ArrowUp: () => set(tone, room + step),
      ArrowDown: () => set(tone, room - step),
      // Larger steps: a quarter of the way across or up.
      PageUp: () => set(tone, room + 25),
      PageDown: () => set(tone, room - 25),
      Home: () => set(tone - 50, room),
      End: () => set(tone + 50, room),
      Delete: reset,
    };
    if (!(event.key in keys)) return;
    keys[event.key]();
    event.preventDefault();
  });

  for (const field of [toneField, roomField]) {
    const apply = () => {
      // "40 warm" means -40.
      let typed = parseFloat(field.value.replace(",", ".").replace("−", "-"));
      if (field === toneField) {
        if (/neutral/i.test(field.value)) typed = 0;
        else if (/warm/i.test(field.value)) typed = -Math.abs(typed);
        if (Number.isFinite(typed)) set(typed, room);
      } else if (Number.isFinite(typed)) {
        set(tone, typed);
      }
    };
    const restore = () => {
      field.value = field === toneField ? showTone(tone) : `${room}%`;
    };
    field.addEventListener("focus", () => field.select());
    field.addEventListener("change", apply);
    field.addEventListener("blur", restore);
    field.addEventListener("keydown", (event) => {
      if (event.key === "Enter") apply();
      else if (event.key !== "Escape") return;
      restore();
      field.select();
      event.preventDefault();
    });
  }

  for (const [i, spot] of spots.entries()) {
    spot.addEventListener("click", () => {
      play(SPOT_SOUNDS[i]);
      set(SPOTS[i].tone, SPOTS[i].room, true);
    });
  }
  find(".pad-reset").addEventListener("click", reset);

  function hold(on: boolean) {
    if (on === comparing) return;
    comparing = on;
    compare.setAttribute("aria-pressed", String(on));
    compare.classList.toggle("primary", on);
    compare.textContent = on ? "Comparing" : "Hold to compare";
    play(on ? "press" : "release");
    send({ type: "set_compare", value: on });
  }
  compare.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    compare.setPointerCapture(event.pointerId);
    hold(true);
  });
  compare.addEventListener("lostpointercapture", () => hold(false));
  compare.addEventListener("pointerup", () => hold(false));
  compare.addEventListener("keydown", (event) => {
    if (event.key !== " " && event.key !== "Enter") return;
    event.preventDefault();
    hold(true);
  });
  compare.addEventListener("keyup", () => hold(false));
  // Whatever takes the focus away also ends the comparison.
  compare.addEventListener("blur", () => hold(false));
  window.addEventListener("blur", () => hold(false));

  draw();

  return (state: { tone: number; room: number; tone_curve: number[] }, stale: boolean) => {
    const step = CURVE_WIDTH / (state.tone_curve.length - 1);
    curve.setAttribute(
      "d",
      state.tone_curve
        .map((db, i) => `${i ? "L" : "M"}${(i * step).toFixed(1)} ${(CURVE_HEIGHT / 2 - db * PER_DB).toFixed(1)}`)
        .join(""),
    );
    // Not while it is being dragged: the engine's answer trails the pointer.
    if (stale || drag || glide.active) return;
    tone = Math.round(state.tone);
    room = Math.round(state.room);
    [shownTone, shownRoom] = [tone, room];
    draw();
  };
}
