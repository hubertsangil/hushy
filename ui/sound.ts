// UI sounds. Rendered by scripts/sounds/thock.mjs into ui/public/sounds/.
// Web Audio, with every sound decoded once. Many can ring at once (a drag across
// the pad's dots), up to a limit; the oldest is cut with a short fade.

const NAMES = [
  "press", "release", "detent", "edge", "reset",
  "spot-natural", "spot-warm", "spot-clear", "spot-studio",
  "light", "tap", "primary", "select", "on", "off", "open", "close", "step", "grab", "confirm", "deny", "done", "power-on", "power-off",
  ...Array.from({ length: 24 }, (_, c) => `dot-${String(c).padStart(2, "0")}`),
];
const MAX_VOICES = 10;
const KEY = "hushy.sound";

let context: AudioContext | null = null;
let master: GainNode | null = null;
const buffers = new Map<string, AudioBuffer>();
const voices: { source: AudioBufferSourceNode; gain: GainNode }[] = [];

/** Sound is on unless turned off. For now: `hushySound(false)` in the console. */
let chosen: string | null = null; // used when the browser blocks storage
export function soundOn() {
  try {
    return (localStorage.getItem(KEY) ?? chosen) !== "off";
  } catch {
    return chosen !== "off";
  }
}
export function setSound(on: boolean) {
  chosen = on ? "on" : "off";
  try {
    localStorage.setItem(KEY, chosen);
  } catch {
    /* the choice lasts until the page closes */
  }
}
(window as unknown as { hushySound: (on: boolean) => void }).hushySound = setSound;

function start() {
  if (context) return;
  context = new AudioContext();
  master = context.createGain();
  master.gain.value = 0.9;
  master.connect(context.destination);
  void Promise.all(
    NAMES.map(async (name) => {
      try {
        const data = await (await fetch(`${(import.meta as { env?: { BASE_URL?: string } }).env?.BASE_URL ?? "/"}sounds/${name}.wav`)).arrayBuffer();
        buffers.set(name, await context!.decodeAudioData(data));
      } catch {
        /* a missing file is a silent sound */
      }
    }),
  ).then(() => undefined);
}

// Made at load, so a global hotkey can sound before anything is clicked. The windows are
// started with autoplay allowed (see tray.rs); where it is not, the first press wakes it.
start();

for (const type of ["pointerdown", "keydown"]) {
  window.addEventListener(
    type,
    () => {
      start();
      void context?.resume();
    },
    { capture: true },
  );
}

// ---- Changes the engine makes (global hotkeys) ---------------------------------
// A hotkey is not a press in any window: the engine changes and every window is told.
// So a change with no press just before it, in this window or another, gets its sound
// from one window. The window with a running audio context goes first; the tray popup,
// which is kept alive hidden, waits a moment longer so the main window wins when both run.

const isTray = location.pathname.includes("tray");
let lastLocal = 0;
let lastState = 0;
let channel: BroadcastChannel | null = null;
try {
  channel = new BroadcastChannel("hushy-sound");
  channel.onmessage = (event) => {
    if (event.data === "local") lastLocal = performance.now();
    else if (event.data === "state") lastState = performance.now();
  };
} catch {
  /* one window only: still works */
}
function heard(kind: "local" | "state") {
  if (kind === "local") lastLocal = performance.now();
  else lastState = performance.now();
  channel?.postMessage(kind);
}

/** Plays the sound for a change nobody pressed for, once, from whichever window can. */
export function cueState(name: string) {
  const wait = (context?.state === "running" ? 0 : 200) + (isTray ? 60 : 0);
  setTimeout(() => {
    const now = performance.now();
    if (now - lastLocal < 500 || now - lastState < 300) return;
    heard("state");
    play(name, 1, 1, true);
  }, wait);
}

/** Plays a sound at `volume` (0 to 1), `rate` times its speed. */
export function play(name: string, volume = 1, rate = 1, fromState = false) {
  if (!fromState) heard("local");
  // In development, the names played so far, for checking which control made which sound.
  if ((import.meta as { env?: { DEV?: boolean } }).env?.DEV) ((window as { __played?: string[] }).__played ??= []).push(name);
  if (!context || !master || !soundOn()) return;
  if (context.state === "suspended") void context.resume();
  const buffer = buffers.get(name);
  if (!buffer) return;
  while (voices.length >= MAX_VOICES) {
    const old = voices.shift()!;
    old.gain.gain.setTargetAtTime(0, context.currentTime, 0.01);
    old.source.stop(context.currentTime + 0.06);
  }
  const source = context.createBufferSource();
  const gain = context.createGain();
  source.buffer = buffer;
  source.playbackRate.value = rate;
  gain.gain.value = volume;
  source.connect(gain).connect(master);
  const voice = { source, gain };
  voices.push(voice);
  source.onended = () => {
    const i = voices.indexOf(voice);
    if (i >= 0) voices.splice(i, 1);
  };
  source.start();
}

/**
 * A drag across a range sounds like the pad's dots: one soft scratch per cell crossed,
 * low at one end and bright at the other, never faster than one every 18 ms.
 * Call the returned function with the position as 0 to 1.
 */
export function scrubber(cells = 24) {
  let cell = -1;
  let last = 0;
  return (position: number, volume = 0.8) => {
    const next = Math.min(cells - 1, Math.max(0, Math.floor(position * cells)));
    const now = performance.now();
    if (next === cell || now - last < 18) return;
    cell = next;
    last = now;
    play(`dot-${String(Math.round((next / (cells - 1)) * 23)).padStart(2, "0")}`, volume);
  };
}

// ---- Sounds by role --------------------------------------------------------
// Controls do not call `play` themselves. A press is read from the markup:
//   role=switch, or a pressed button on its own   on / off
//   a pressed button inside a segmented switch,
//   a radio, an option                            select
//   the main action (.primary)                    primary
//   an icon or a text action                      light
//   anything else that is a button                tap
// Custom controls opt out with data-sound="off" (they play their own), or pick a
// pair with data-sound="power". Sound plays on press, as a touchscreen's tick does,
// and for the keyboard on the click it makes.

const PRESSABLE = 'button, [role="switch"], [role="radio"], [role="option"], [role="menuitem"]';
let pressed = false;

function roleOf(el: HTMLElement): { name: string; volume?: number } | null {
  if (el.closest('[data-sound="off"]')) return null;
  if ((el as HTMLButtonElement).disabled || el.getAttribute("aria-disabled") === "true") return null;
  const on = el.getAttribute("aria-checked") ?? el.getAttribute("aria-pressed");
  const kind = el.dataset.sound;
  if (el.getAttribute("role") === "switch" || (on !== null && !el.closest(".segmented") && el.getAttribute("role") !== "radio")) {
    return { name: on === "true" ? (kind === "power" ? "power-off" : "off") : kind === "power" ? "power-on" : "on" };
  }
  if (el.closest(".segmented") && on === "true") return null; // already the one shown
  if (el.closest(".segmented") || el.getAttribute("role") === "radio" || el.getAttribute("role") === "option") return { name: "select" };
  if (el.classList.contains("keycap")) return { name: el.classList.contains("recording") ? "off" : "on" };
  if (el.classList.contains("play-button")) {
    const label = el.getAttribute("aria-label") ?? "";
    return { name: /record/i.test(label) ? "on" : /stop/i.test(label) ? "off" : "tap" };
  }
  // Buttons by weight: the main action is firmest, icons and text actions lightest.
  if (el.classList.contains("primary")) return { name: "primary" };
  if (el.classList.contains("icon-button") || el.classList.contains("text-action") || el.classList.contains("small-button")) return { name: "light" };
  if (el.classList.contains("popup-preset") || el.classList.contains("mic-row")) return { name: "select" };
  return { name: "tap" };
}

function cueFor(target: EventTarget | null) {
  const el = (target as Element | null)?.closest?.<HTMLElement>(PRESSABLE);
  if (!el) return;
  const role = roleOf(el);
  if (role) play(role.name, role.volume);
}

document.addEventListener(
  "pointerdown",
  (event) => {
    if (event.button !== 0) return;
    pressed = true;
    cueFor(event.target);
  },
  { capture: true },
);
for (const end of ["pointerup", "pointercancel"]) {
  document.addEventListener(end, () => setTimeout(() => (pressed = false), 60), { capture: true });
}
document.addEventListener(
  "click",
  (event) => {
    // A mouse or touch press already sounded; a click with no press is the keyboard's.
    if (pressed) return;
    cueFor(event.target);
  },
  { capture: true },
);

// A warning that appears is a refusal; an element marked data-sound-show plays that sound when it is shown.
new MutationObserver((records) => {
  for (const record of records) {
    const el = record.target as HTMLElement;
    if (record.attributeName !== "hidden" || el.hidden || record.oldValue === null) continue;
    if (el.classList.contains("warning")) play("deny");
    else if (el.dataset.soundShow) play(el.dataset.soundShow);
  }
}).observe(document.documentElement, { subtree: true, attributes: true, attributeFilter: ["hidden"], attributeOldValue: true });

// Dialogs: watch the open attribute. Deleting makes its own sound (the button's tap), so no close.
new MutationObserver((records) => {
  for (const record of records) {
    const el = record.target;
    if (!(el instanceof HTMLDialogElement)) continue;
    if (el.open && record.oldValue === null) play("open");
    else if (!el.open && record.oldValue !== null && el.returnValue !== "delete") play("close");
  }
}).observe(document.documentElement, { subtree: true, attributes: true, attributeFilter: ["open"], attributeOldValue: true });
