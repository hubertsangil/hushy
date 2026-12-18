// The tray popup: a client of the engine like the window, with no audio or
// settings logic of its own. It closes when it loses the focus.
// First, so the browser preview has its stand-in engine before anything asks it.
import "./dev-engine";
import { cueState } from "./sound";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import "@fontsource-variable/geist";
import "./tokens.css";
import "./app.css";
import "./tray.css";
import { applyAppearance, type Appearance } from "./appearance";
import type { Option } from "./dropdown";
import { levelBar, type Reading } from "./meter";
import { hotkeyText } from "./hotkeys";
import { describe, type StatusState } from "./status";

/** The part of the engine's `State` the popup shows. */
interface State extends StatusState {
  presets: Option[];
  preset: string | null;
  appearance: Appearance;
}

type Command =
  | { type: "set_noise" | "set_mute" | "set_bypass"; value: boolean }
  | { type: "select_preset"; value: string };

const $ = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!;

const noise = $<HTMLButtonElement>("#noise");
const noiseTitle = $("#noise-title");
const noiseDetail = $("#noise-detail");
const mute = $<HTMLButtonElement>("#mute");
const bypass = $<HTMLButtonElement>("#bypass");
const presetName = $("#preset-name");
const presets = $("#presets");
const showInput = levelBar($("#input-level"), "Input level", "No input");
const popup = getCurrentWebviewWindow();
let current: State | null = null;
let sending = false;

async function send(command: Command) {
  sending = true;
  try {
    render(await invoke<State>("send", { command }));
  } finally {
    sending = false;
  }
}

const CHECK = `<svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8.5 3.5 3.5L13 5" /></svg>`;

function render(state: State) {
  const before = current;
  current = state;
  // A change nobody pressed for, such as a global hotkey, still gets its sound.
  if (before) {
    if (before.noise !== state.noise) cueState(state.noise ? "power-on" : "power-off");
    else if (before.mute !== state.mute) cueState(state.mute ? "on" : "off");
    else if (before.bypass !== state.bypass) cueState(state.bypass ? "on" : "off");
    else if (before.preset !== state.preset) cueState("select");
  }
  // The theme of the window, also in the popup.
  applyAppearance(state.appearance);
  const preset = state.presets.find((p) => p.id === state.preset);
  presetName.textContent = preset ? `${preset.name} preset` : "";

  // The card switches noise cancellation; it also says what needs attention.
  const [title, sentence] = describe(state).text;
  // The selectors the window's sentence points to are not here.
  const warning = sentence.startsWith("!") ? sentence.replace(" below", "") : null;
  const attention = state.tray === "error" ? `! ${title}` : warning;
  noise.setAttribute("aria-pressed", String(state.noise));
  noise.classList.toggle("on", state.noise);
  noiseTitle.textContent = state.noise ? "Noise cancelling on" : "Noise cancelling off";
  const keys = hotkeyText(state.hotkeys, "noise");
  noiseDetail.textContent = attention ?? keys ?? (state.noise ? "Click to turn it off" : "Click to turn it on");
  noiseDetail.title = attention ?? "";

  showSwitch(mute, state.mute, "Mute", "Muted");
  showSwitch(bypass, state.bypass, "Bypass", "Bypassed");
  renderPresets(state);
}

/** Says in words, not only by inversion, whether a switch is on. */
function showSwitch(button: HTMLButtonElement, on: boolean, off: string, pressed: string) {
  button.setAttribute("aria-pressed", String(on));
  button.classList.toggle("primary", on);
  button.textContent = on ? pressed : off;
}

function renderPresets(state: State) {
  const focused = document.activeElement?.closest("li")?.dataset.id;
  presets.replaceChildren(
    ...state.presets.map(({ id, name }) => {
      const row = document.createElement("li");
      row.dataset.id = id;
      const button = document.createElement("button");
      button.type = "button";
      button.className = "popup-preset type-label";
      const inUse = id === state.preset;
      if (inUse) button.setAttribute("aria-current", "true");
      button.innerHTML = `<span></span>${inUse ? CHECK : ""}`;
      button.firstElementChild!.textContent = name;
      button.addEventListener("click", () => {
        if (!inUse) void send({ type: "select_preset", value: id });
      });
      row.append(button);
      return row;
    }),
  );
  if (focused) presets.querySelector<HTMLElement>(`li[data-id="${CSS.escape(focused)}"] button`)?.focus();
  presets.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" });
}

noise.addEventListener("click", () => {
  if (current) void send({ type: "set_noise", value: !current.noise });
});
mute.addEventListener("click", () => {
  if (current) void send({ type: "set_mute", value: !current.mute });
});
bypass.addEventListener("click", () => {
  if (current) void send({ type: "set_bypass", value: !current.bypass });
});
$("#open").addEventListener("click", () => void invoke("open_hushy"));
$("#quit").addEventListener("click", () => void invoke("quit"));
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") void popup.hide();
});
document.addEventListener("contextmenu", (event) => event.preventDefault());

let reading = false;
setInterval(async () => {
  // Nothing to draw while the popup is hidden, which is most of the time.
  if (reading || !current || document.hidden) return;
  reading = true;
  try {
    const meters = await invoke<{ input: Reading }>("meters");
    showInput(current.status === "running" ? meters.input : null);
  } finally {
    reading = false;
  }
}, 1000 / 30);

// What changed elsewhere: the window, or the engine on its own.
void popup.listen<State>("state", (event) => {
  if (!sending) render(event.payload);
});

// The window lives hidden between clicks, so it is drawn once now and again each
// time it is shown, in case a change reached it while it was away.
async function refresh() {
  try {
    render(await invoke<State>("state"));
    presets.scrollTop = 0;
    presets.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" });
  } catch (error) {
    console.error(error);
  }
}
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) void refresh();
});
void refresh();
