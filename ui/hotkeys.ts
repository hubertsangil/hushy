// Global hotkeys: how keys read, the hints that name them, and the Hotkeys
// rows of Settings. The engine keeps the keys and says which are refused or
// not available; this only shows them and passes on the keys pressed.

import { play } from "./sound";
import { succeed } from "./success";

export type HotkeyAction = "noise" | "mute" | "next_preset" | "bypass";

/** Mirrors the engine's `Hotkey`. Keys read `Ctrl+Alt+N`, with Super for Win or Command. */
export interface Hotkey {
  action: HotkeyAction;
  keys: string;
  available: boolean;
}

export interface HotkeyState {
  hotkeys: Hotkey[];
  recording_hotkey: HotkeyAction | null;
  hotkey_problem: string | null;
}

export type HotkeyCommand =
  | { type: "set_hotkey"; value: { action: HotkeyAction; keys: string } }
  | { type: "record_hotkey"; value: HotkeyAction | null };

const MAC = navigator.userAgent.includes("Mac");
const NAMES: Record<string, string> = MAC
  ? { Ctrl: "Control", Alt: "Option", Super: "Command" }
  : { Ctrl: "Ctrl", Alt: "Alt", Super: "Win" };

/** `Ctrl+Alt+N` in text, `Ctrl + Alt + N` on a keycap; macOS names on macOS. */
export function shownKeys(keys: string, keycap = false): string {
  return keys
    .split("+")
    .map((part) => NAMES[part] ?? part)
    .join(keycap ? " + " : "+");
}

/** The keys of a hotkey to name in a hint, or null while they do nothing. */
export function hotkeyText(hotkeys: Hotkey[] | undefined, action: HotkeyAction): string | null {
  const hotkey = hotkeys?.find((h) => h.action === action);
  return hotkey?.available ? shownKeys(hotkey.keys) : null;
}

const LABELS: [HotkeyAction, string][] = [
  ["noise", "Noise cancel"],
  ["mute", "Mute mic"],
  ["next_preset", "Next preset"],
  ["bypass", "Bypass"],
];

const MODIFIERS = ["Control", "Alt", "Shift", "Meta", "OS", "AltGraph"];
const NAMED = ["Space", "Home", "End", "PageUp", "PageDown", "Insert", "Delete"];

/**
 * The letter each letter key types on the user's layout, where the browser
 * can say. Windows and Linux register a hotkey by the letter it types, so on
 * AZERTY the key in the place of Q types A and is registered as A.
 */
let layout: Map<string, string> | null = null;
const keyboard = (navigator as { keyboard?: { getLayoutMap?: () => Promise<Map<string, string>> } }).keyboard;
void keyboard?.getLayoutMap?.().then((map) => (layout = map), () => {});

const letter = (text: string | undefined) => (text && /^[a-z]$/i.test(text) ? text.toUpperCase() : null);

/**
 * The key after the modifiers. Letters are taken by the letter they type, as
 * Windows and Linux register them; macOS registers keys by their place, so
 * there it is the place. With Ctrl+Alt (AltGr on some layouts) a key can type
 * something else, so the layout's letter for that place comes next. Digits and
 * other keys are taken by their place, as all three systems do.
 */
function keyName(event: KeyboardEvent): string {
  const code = event.code;
  if (/^Key[A-Z]$/.test(code)) {
    const typed = MAC ? null : (letter(event.key) ?? letter(layout?.get(code)));
    return typed ?? code.slice(3);
  }
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (code.startsWith("Arrow")) return code.slice(5);
  if (/^F\d+$/.test(code) || NAMED.includes(code)) return code;
  // The engine says why it does not take it.
  return code;
}

/** The keys of a key press, written as the engine reads them. */
function pressed(event: KeyboardEvent): string {
  const parts = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  if (event.metaKey) parts.push("Super");
  parts.push(keyName(event));
  return parts.join("+");
}

/**
 * The Hotkeys panel's rows: a keycap for each hotkey. A click records new
 * keys; Esc, Tab or a click elsewhere stops without a change.
 */
export function hotkeyRows(
  container: HTMLElement,
  problem: HTMLElement,
  send: (command: HotkeyCommand) => void,
): (state: HotkeyState) => void {
  let recording: HotkeyAction | null = null;
  /** The hotkey whose new keys were just sent, until the engine answers. */
  let sent: HotkeyAction | null = null;
  const stop = () => {
    if (recording) send({ type: "record_hotkey", value: null });
  };
  const keycaps = new Map<HotkeyAction, HTMLButtonElement>();
  container.replaceChildren(
    ...LABELS.map(([action, label]) => {
      const row = document.createElement("div");
      row.className = "setting-row hotkey-row";
      const name = document.createElement("span");
      name.className = "type-label";
      name.id = `hotkey-${action}`;
      name.textContent = label;
      const keycap = document.createElement("button");
      keycap.type = "button";
      keycap.className = "keycap type-label";
      keycap.setAttribute("aria-describedby", problem.id);
      keycap.addEventListener("click", () => {
        if (recording === action) stop();
        else send({ type: "record_hotkey", value: action });
      });
      keycap.addEventListener("blur", () => {
        if (recording === action) stop();
      });
      keycap.addEventListener("keydown", (event) => {
        if (recording !== action) return;
        const plain = !(event.ctrlKey || event.altKey || event.metaKey || event.shiftKey);
        if (plain && event.key === "Tab") return stop();
        event.preventDefault();
        event.stopPropagation();
        if (plain && event.key === "Escape") return stop();
        if (MODIFIERS.includes(event.key) || event.repeat) return;
        sent = action;
        send({ type: "set_hotkey", value: { action, keys: pressed(event) } });
      });
      keycaps.set(action, keycap);
      row.append(name, keycap);
      return row;
    }),
  );

  return (state) => {
    // Recording ended with no problem: the keys were taken.
    if (recording && !state.recording_hotkey && !state.hotkey_problem) play("confirm");
    const taken = sent !== null && !state.recording_hotkey && !state.hotkey_problem ? sent : null;
    if (!state.recording_hotkey) sent = null;
    recording = state.recording_hotkey;
    for (const [action, label] of LABELS) {
      const keycap = keycaps.get(action)!;
      const hotkey = state.hotkeys.find((h) => h.action === action);
      const keys = hotkey ? shownKeys(hotkey.keys, true) : "";
      const on = recording === action;
      keycap.classList.toggle("recording", on);
      keycap.setAttribute("aria-pressed", String(on));
      // Only the text is replaced, so a success check on the keycap stays.
      const text = on ? "Press new keys…" : keys;
      if (keycap.firstChild?.nodeType === Node.TEXT_NODE) keycap.firstChild.nodeValue = text;
      else keycap.prepend(text);
      keycap.setAttribute("aria-label", on ? `${label}: press new keys, or Esc to keep ${keys}` : `${label}: ${keys}. Change`);
    }
    if (taken) succeed(keycaps.get(taken)!, `${LABELS.find(([a]) => a === taken)![1]} keys set`, false);
    problem.hidden = state.hotkey_problem === null;
    problem.textContent = state.hotkey_problem ?? "";
  };
}
