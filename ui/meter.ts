/** Mirrors the engine's `Meter`. */
export interface Reading {
  db: number;
  clipped: boolean;
}

/** What the engine reports for silence. */
const FLOOR = -120;
/** How fast a level bar drops, in dB a second; it rises at once. */
const FALL = 30;
const PEAK_HOLD_MS = 1000;
/** Long enough to read the warning after a single clipped sample. */
const CLIP_HOLD_MS = 2000;

const clamp = (value: number) => Math.min(1, Math.max(0, value));

/** Height on the scale, 0 to 1: -24 dB sits halfway, so speech gets the most room. */
const position = (db: number) => clamp(db >= -24 ? 0.5 + (db + 24) / 48 : (db + 60) / 72);

export interface MeterOptions {
  /** Read out in place of `name`, where that alone says too little. */
  label?: string;
  scale?: boolean;
  /** What silence reads as. */
  floor?: number;
  /** Height on the meter, 0 to 1, of a reading. */
  height?: (db: number) => number;
}

/**
 * A vertical level meter with its peak line, reading and clip warning, built
 * inside `root`. The returned function shows a new reading, or `null` while no
 * audio runs, and says what is on screen now.
 */
export function meter(root: HTMLElement, name: string, idle: string, options: MeterOptions = {}) {
  const { label = `${name} level`, scale = false, floor = FLOOR, height = position } = options;
  root.classList.add("meter");
  root.innerHTML = `
    <span class="meter-name type-caption" aria-hidden="true">${name}</span>
    <div class="meter-track" role="img" aria-label="${label}">
      <div class="meter-level"></div>
      <div class="meter-peak"></div>
      <div class="clip-box" aria-hidden="true" hidden><svg class="icon" viewBox="0 0 16 16"><path d="M8 2.5 14 13H2L8 2.5ZM8 6.5v3M8 11.5v.01"/></svg></div>
    </div>
    ${scale ? `<div class="meter-scale type-caption" aria-hidden="true"><span>0</span><span>-24</span><span>-60</span></div>` : ""}
    <span class="meter-reading type-label"></span>`;
  const find = (selector: string) => root.querySelector<HTMLElement>(selector)!;
  const clipBox = find(".clip-box");
  const track = find(".meter-track");
  const level = find(".meter-level");
  const peakLine = find(".meter-peak");
  const text = find(".meter-reading");

  let shown = floor;
  let peak = floor;
  let peakAt = 0;
  let clipUntil = 0;
  let updatedAt = 0;

  return (reading: Reading | null) => {
    const now = performance.now();
    const db = reading?.db ?? floor;
    shown = reading ? Math.max(db, shown - (FALL * (now - updatedAt)) / 1000) : floor;
    updatedAt = now;
    if (!reading || db >= peak || now - peakAt > PEAK_HOLD_MS) {
      peak = db;
      peakAt = now;
    }
    if (reading?.clipped) clipUntil = now + CLIP_HOLD_MS;
    if (!reading) clipUntil = 0;
    const clipping = now < clipUntil;

    const words = !reading
      ? idle
      : clipping
        ? "Clipping"
        : shown <= floor
          ? "Silent"
          : `${Math.round(shown) || 0} dB`;
    clipBox.hidden = !clipping;
    root.classList.toggle("clipping", clipping);
    level.style.height = `${height(shown) * 100}%`;
    peakLine.hidden = height(peak) === 0;
    peakLine.style.bottom = `calc((100% - 2px) * ${height(peak)})`;
    if (text.textContent !== words) text.textContent = words;
    track.setAttribute("aria-label", `${label}: ${words}`);
    return { db: shown, clipping };
  };
}

/**
 * A horizontal level bar, 8 high (tray popup), with the same scale and fall as
 * the vertical meter. `track` gets the level inside it. The returned function
 * shows a new reading, or `null` while no audio runs.
 */
export function levelBar(track: HTMLElement, label: string, idle: string) {
  track.classList.add("level-bar");
  track.setAttribute("role", "img");
  track.innerHTML = `<div class="level-bar-fill"></div>`;
  const fill = track.firstElementChild as HTMLElement;
  let shown = FLOOR;
  let updatedAt = 0;
  let said = "";

  return (reading: Reading | null) => {
    const now = performance.now();
    shown = reading ? Math.max(reading.db, shown - (FALL * (now - updatedAt)) / 1000) : FLOOR;
    updatedAt = now;
    fill.style.width = `${position(shown) * 100}%`;
    const words = !reading ? idle : shown <= FLOOR ? "Silent" : `${Math.round(shown) || 0} dB`;
    if (words !== said) track.setAttribute("aria-label", `${label}: ${(said = words)}`);
  };
}
