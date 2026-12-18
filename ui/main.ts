// First, so the browser preview has its stand-in engine before anything asks it.
import "./dev-engine";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import "@fontsource-variable/geist";
import "./tokens.css";
import "./app.css";
import { appearancePage, applyAppearance, type Appearance, type AppearanceCommand } from "./appearance";
import { clipView, type Clip, type ClipCommand } from "./clip";
import { dropdown, type Option } from "./dropdown";
import { cueState } from "./sound";
import { equalizer, type Band, type EqCommand } from "./eq";
import { fader } from "./fader";
import { hotkeyRows, hotkeyText, type HotkeyCommand, type HotkeyState } from "./hotkeys";
import { field } from "./field";
import { meshMotion } from "./mesh";
import { meter, type Reading } from "./meter";
import { presetRows, type PresetCommand } from "./presets";
import { CABLE } from "./cable";
import { setupView as setupGuide, type SetupState } from "./setup";
import { describe, type StatusState } from "./status";
import { reduced } from "./glide";
import { clearSuccess, succeed } from "./success";
import { playSplash } from "./splash";

/** Mirrors the engine's `State`. */
interface State extends StatusState, HotkeyState, SetupState {
  strength: number;
  gain_db: number;
  gain_on: boolean;
  eq_on: boolean;
  eq: Band[];
  eq_curve: number[];
  tone_eq: Band[];
  rate: number;
  tone: number;
  room: number;
  gate_on: boolean;
  gate: { threshold_db: number; attack_ms: number; hold_ms: number; release_ms: number };
  compressor_on: boolean;
  compressor: { threshold_db: number; ratio: number; attack_ms: number; release_ms: number; makeup_db: number };
  limiter_on: boolean;
  limiter: { ceiling_db: number; release_ms: number };
  tone_curve: number[];
  default_mic: boolean;
  presets: Option[];
  preset: string | null;
  preset_problem: string | null;
  clip: Clip | null;
  clip_processed: boolean;
  clip_problem: string | null;
  appearance: Appearance;
}

type Command =
  | { type: "select_input" | "select_output"; value: string }
  | {
      type: "set_noise" | "set_mute" | "set_bypass" | "set_gain_on" | "set_gate_on" | "set_compressor_on" | "set_limiter_on";
      value: boolean;
    }
  | { type: "set_gain" | "set_strength"; value: number }
  | { type: "set_gate_threshold" | "set_gate_attack" | "set_gate_hold" | "set_gate_release"; value: number }
  | {
      type:
        | "set_compressor_threshold"
        | "set_compressor_ratio"
        | "set_compressor_attack"
        | "set_compressor_release"
        | "set_compressor_makeup"
        | "set_limiter_ceiling"
        | "set_limiter_release";
      value: number;
    }
  | EqCommand
  | PresetCommand
  | ClipCommand
  | HotkeyCommand
  | AppearanceCommand
  | { type: "listen_to_inputs"; value: boolean }
  | { type: "refresh" };

// First thing on screen, before the engine answers.
playSplash();

const $ = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!;

const headline = $("#headline");
const detail = $("#detail");
const mesh = $<HTMLButtonElement>("#mesh");
const meshMoves = meshMotion(mesh.querySelector<SVGSVGElement>(".dots")!, () => current?.appearance.reduce_motion ?? false);
const setupCable = $<HTMLButtonElement>("#setup-cable");
const mute = $<HTMLButtonElement>("#mute");
const bypass = $<HTMLButtonElement>("#bypass");
const presetProblem = $("#preset-problem");
const presetSlot = $(".status-preset");
let current: State | null = null;
/** Why the voice is too loud, while it is. */
let tooLoud: string | null = null;

/** Commands not yet sent; a newer one of a kind replaces the older. */
const queued = new Map<string, Command>();
let sending: Promise<void> | null = null;

/** One at a time, so that a dragged fader never builds up a backlog. */
function send(command: Command) {
  // Each band of the equalizer is a kind of its own, and so is each preset.
  const kind =
    command.type === "set_band"
      ? `band ${command.value.index}`
      : command.type === "reset_band"
        ? `band ${command.value}`
        : command.type.endsWith("_preset") || command.type.endsWith("_hotkey")
          ? JSON.stringify(command)
          : command.type;
  queued.set(kind, command);
  return (sending ??= (async () => {
    for (const [waiting, next] of queued) {
      queued.delete(waiting);
      render(await invoke<State>("send", { command: next }));
    }
  })().finally(() => (sending = null)));
}

const refresh = () => send({ type: "refresh" });
const showInput = dropdown($("#input"), "Microphone", refresh, (id) =>
  void send({ type: "select_input", value: id }),
);
const showOutput = dropdown(
  $("#output"),
  "Output device",
  refresh,
  (id) => void send({ type: "select_output", value: id }),
  `Apps listen to the virtual cable. In your apps, choose ${CABLE.mic} as the microphone.`,
);
const showPreset = dropdown($("#preset"), "Preset", async () => {}, (id) =>
  void send({ type: "select_preset", value: id }),
);
const showClip = clipView($("#test"), (command) => void send(command));
const showHotkeys = hotkeyRows($("#hotkey-rows"), $("#hotkey-problem"), (command) => void send(command));
const showAppearance = appearancePage($("#settings-appearance"), (command) => void send(command));
const showPresetRows = presetRows($("#preset-rows"), $<HTMLDialogElement>("#delete-dialog"), (command) => send(command));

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
  applyAppearance(state.appearance);
  showAppearance(state.appearance);
  showInput({ options: state.inputs, selected: state.input });
  showOutput({ options: state.outputs, selected: state.output });
  const preset = state.presets.find((p) => p.id === state.preset) ?? null;
  const nextKeys = hotkeyText(state.hotkeys, "next_preset");
  showPreset({ options: state.presets, selected: preset, hint: nextKeys ? `${nextKeys} for next` : null });
  showPresetRows({ presets: state.presets, preset: state.preset });
  showHotkeys(state);
  $("#export-preset").setAttribute("aria-label", preset ? `Export ${preset.name}` : "Export");
  presetProblem.hidden = state.preset_problem === null;
  presetProblem.textContent = state.preset_problem ? `! ${state.preset_problem}` : "";
  const { text, lit } = describe(state, tooLoud);
  [headline.textContent, detail.textContent] = text;
  detail.classList.toggle("warning", text[1].startsWith("!"));
  mesh.setAttribute("aria-pressed", String(state.noise));
  mesh.classList.toggle("lit", lit);
  mesh.classList.toggle("muted", state.mute);
  // Muted wins over bypass, as it does for the sound and the tray icon.
  mesh.classList.toggle("bypass", state.bypass && !state.mute);
  meshMoves.mode(lit ? "lit" : state.status === "failed" ? "apart" : "still");
  renderAdvanced(state, text);
  showSwitch(mute, state.mute, "Mute", "Muted");
  showSwitch(bypass, state.bypass, "Bypass", "Bypassed");
  setupCable.hidden = state.cable !== null;
  // The action takes the preset's place under the status.
  presetSlot.hidden = state.cable === null;
  setup.render(state);
  showClip(state);
}

/** Says in words, not only by inversion, whether a switch is on. */
function showSwitch(button: HTMLButtonElement, on: boolean, off: string, pressed: string) {
  button.setAttribute("aria-pressed", String(on));
  button.classList.toggle("primary", on);
  button.querySelector("span")!.textContent = on ? pressed : off;
}

mute.addEventListener("click", () => {
  if (current) void send({ type: "set_mute", value: !current.mute });
});
bypass.addEventListener("click", () => {
  if (current) void send({ type: "set_bypass", value: !current.bypass });
});

mesh.addEventListener("click", () => {
  if (current) void send({ type: "set_noise", value: !current.noise });
});

// Gain, noise strength and the Advanced view.

const signed = (db: number) => `${db > 0 ? "+" : ""}${db.toFixed(1)} dB`;
const gainFader = (root: HTMLElement, tick?: string) =>
  fader(root, {
    name: "Gain",
    label: "Input gain",
    min: -24,
    max: 24,
    step: 0.5,
    fine: 0.1,
    initial: 0,
    format: signed,
    tick,
    change: (value) => void send({ type: "set_gain", value }),
  });
const showGain = [gainFader($("#gain"), "0 dB"), gainFader($("#strip-gain"))];
const showStrength = fader($("#strength"), {
  name: "Strength",
  label: "Noise cancellation strength",
  min: 0,
  max: 100,
  step: 1,
  fine: 1,
  initial: 100,
  format: (percent) => `${Math.round(percent)}%`,
  change: (value) => void send({ type: "set_strength", value }),
});

const showThreshold = fader($("#threshold"), {
  name: "Threshold",
  label: "Gate threshold",
  min: -80,
  max: 0,
  step: 1,
  fine: 0.5,
  initial: -45,
  format: (db) => `${db} dB`,
  change: (value) => void send({ type: "set_gate_threshold", value }),
});
const showAttack = field($("#attack"), {
  name: "Attack",
  label: "Gate attack",
  unit: "ms",
  min: 0.1,
  max: 100,
  step: 1,
  fine: 0.1,
  initial: 3,
  change: (value) => void send({ type: "set_gate_attack", value }),
});
const showHold = field($("#hold"), {
  name: "Hold",
  label: "Gate hold",
  unit: "ms",
  min: 0,
  max: 1000,
  step: 10,
  fine: 1,
  initial: 120,
  change: (value) => void send({ type: "set_gate_hold", value }),
});
const showRelease = field($("#release"), {
  name: "Release",
  label: "Gate release",
  unit: "ms",
  min: 10,
  max: 1000,
  step: 10,
  fine: 1,
  initial: 150,
  change: (value) => void send({ type: "set_gate_release", value }),
});

const showCompThreshold = fader($("#comp-threshold"), {
  name: "Thresh.",
  label: "Compressor threshold",
  min: -60,
  max: 0,
  step: 1,
  fine: 0.5,
  initial: -18,
  format: (db) => `${db} dB`,
  change: (value) => void send({ type: "set_compressor_threshold", value }),
});
const showRatio = fader($("#ratio"), {
  name: "Ratio",
  label: "Compressor ratio",
  min: 1,
  max: 20,
  step: 0.5,
  fine: 0.1,
  initial: 3,
  format: (ratio) => `${ratio}:1`,
  change: (value) => void send({ type: "set_compressor_ratio", value }),
});
const showCompAttack = field($("#comp-attack"), {
  name: "Attack",
  label: "Compressor attack",
  unit: "ms",
  min: 0.1,
  max: 100,
  step: 1,
  fine: 0.1,
  initial: 10,
  change: (value) => void send({ type: "set_compressor_attack", value }),
});
const showCompRelease = field($("#comp-release"), {
  name: "Release",
  label: "Compressor release",
  unit: "ms",
  min: 10,
  max: 1000,
  step: 10,
  fine: 1,
  initial: 120,
  change: (value) => void send({ type: "set_compressor_release", value }),
});
const showMakeup = field($("#makeup"), {
  name: "Makeup",
  label: "Compressor makeup gain",
  unit: "dB",
  min: 0,
  max: 24,
  step: 0.5,
  fine: 0.1,
  initial: 3,
  format: (db) => `${db > 0 ? "+" : ""}${db} dB`,
  change: (value) => void send({ type: "set_compressor_makeup", value }),
});

const showCeiling = fader($("#ceiling"), {
  name: "Ceiling",
  label: "Limiter ceiling",
  min: -24,
  max: 0,
  step: 0.5,
  fine: 0.1,
  initial: -1,
  format: (db) => `${db} dB`,
  change: (value) => void send({ type: "set_limiter_ceiling", value }),
});
const showLimitRelease = field($("#limit-release"), {
  name: "Release",
  label: "Limiter release",
  unit: "ms",
  min: 1,
  max: 1000,
  step: 10,
  fine: 1,
  initial: 50,
  change: (value) => void send({ type: "set_limiter_release", value }),
});

const noiseButton = $<HTMLButtonElement>("#noise-button");
const gainOn = $("#gain-on");
const noiseOn = $("#noise-on");
const gateOn = $("#gate-on");
const compressorOn = $("#compressor-on");
const limiterOn = $("#limiter-on");

const showEq = equalizer($("#eq"), (command) => void send(command));

function renderAdvanced(state: State, [title, sentence]: [string, string]) {
  showEq(state, queued.size > 0);
  // While a change is still on its way, the faders are ahead of the engine.
  if (!queued.size) {
    for (const show of showGain) show(state.gain_db, !state.gain_on);
    showStrength(state.strength, !state.noise);
    showThreshold(state.gate.threshold_db, !state.gate_on);
    showAttack(state.gate.attack_ms);
    showHold(state.gate.hold_ms);
    showRelease(state.gate.release_ms);
    showCompThreshold(state.compressor.threshold_db, !state.compressor_on);
    showRatio(state.compressor.ratio, !state.compressor_on);
    showCompAttack(state.compressor.attack_ms);
    showCompRelease(state.compressor.release_ms);
    showMakeup(state.compressor.makeup_db);
    showCeiling(state.limiter.ceiling_db, !state.limiter_on);
    showLimitRelease(state.limiter.release_ms);
  }
  gainOn.setAttribute("aria-checked", String(state.gain_on));
  noiseOn.setAttribute("aria-checked", String(state.noise));
  gateOn.setAttribute("aria-checked", String(state.gate_on));
  compressorOn.setAttribute("aria-checked", String(state.compressor_on));
  limiterOn.setAttribute("aria-checked", String(state.limiter_on));
  noiseButton.setAttribute("aria-pressed", String(state.noise));
  noiseButton.classList.toggle("primary", state.noise);
  noiseButton.querySelector("span")!.textContent = state.noise ? "Noise cancel on" : "Noise cancel off";
  // This view has no headline, so only what needs attention is said.
  const attention = state.status !== "running" || state.cable === null || sentence.startsWith("!");
  // The selectors are not below here, as they are under the Simple view's sentence.
  const said = `${title}. ${sentence.replace(/^! /, "").replace(" below", "")}`;
  $("#notice").textContent = attention ? `! ${said}` : "";
}

const toggleNoise = () => {
  if (current) void send({ type: "set_noise", value: !current.noise });
};
noiseButton.addEventListener("click", toggleNoise);
noiseOn.addEventListener("click", toggleNoise);
gainOn.addEventListener("click", () => {
  if (current) void send({ type: "set_gain_on", value: !current.gain_on });
});

gateOn.addEventListener("click", () => {
  if (current) void send({ type: "set_gate_on", value: !current.gate_on });
});
compressorOn.addEventListener("click", () => {
  if (current) void send({ type: "set_compressor_on", value: !current.compressor_on });
});
limiterOn.addEventListener("click", () => {
  if (current) void send({ type: "set_limiter_on", value: !current.limiter_on });
});

// The level meters.

const showInputLevel = meter($("#input-meter"), "Input", "No input", { scale: true });
const showOutputLevel = meter($("#output-meter"), "Output", "Silent");
const showGained = meter($("#gained-meter"), "Level", "No input", { label: "Level after gain" });
const showGateLevel = meter($("#gate-meter"), "Level", "No input", { label: "Level into the gate" });
const showRemoved = meter($("#removed-meter"), "Removed", "Nothing", {
  label: "Noise removed",
  floor: 0,
  height: (db) => Math.min(1, db / 40),
});
/** Gain reduction reads from the bottom up, 24 dB filling the meter. */
const reduction = { floor: 0, height: (db: number) => Math.min(1, db / 24) };
const showCompressed = meter($("#comp-meter"), "Reduction", "Nothing", {
  label: "Compressor gain reduction",
  ...reduction,
});
const showLimited = meter($("#limit-meter"), "Reduction", "Nothing", {
  label: "Limiter gain reduction",
  ...reduction,
});
const showLevel = meter($("#level-meter"), "Level", "Silent", { label: "Output level" });
/** How long the output peak stays up. */
const PEAK_MS = 3000;
let peak = { db: -120, at: 0 };
let reading = false;

async function updateMeters() {
  if (reading || document.hidden || !current) return;
  reading = true;
  try {
    const meters = await invoke<{
      input: Reading;
      output: Reading;
      gained: Reading;
      gate: Reading;
      removed_db: number;
      compressed_db: number;
      limited_db: number;
      latency_ms: number;
    }>("meters");
    const running = current.status === "running";
    const input = showInputLevel(running ? meters.input : null);
    showOutputLevel(running ? meters.output : null);
    showLevel(running ? meters.output : null);
    const gained = showGained(running ? meters.gained : null);
    showGateLevel(running ? meters.gate : null);
    showRemoved(running ? { db: meters.removed_db, clipped: false } : null);
    showCompressed(running ? { db: meters.compressed_db, clipped: false } : null);
    showLimited(running ? { db: meters.limited_db, clipped: false } : null);
    const now = performance.now();
    if (!running || meters.output.db >= peak.db || now - peak.at > PEAK_MS) {
      peak = { db: running ? meters.output.db : -120, at: now };
    }
    $("#peak").textContent = peak.db > -120 ? `${Math.round(peak.db) || 0} dB` : "–";
    const latency = running && meters.latency_ms > 0 ? `${Math.round(meters.latency_ms)} ms` : "–";
    $("#latency").textContent = latency;
    // The mesh follows the voice, and its outer ring the noise taken away.
    meshMoves.level(input.db, running ? meters.removed_db : 0);
    // Lowering the gain cannot help a microphone that clips by itself.
    const loud = input.clipping
      ? "Your microphone is too loud. Lower its level in your sound settings"
      : gained.clipping
        ? "Your voice is too loud. Lower the gain"
        : null;
    if (loud !== tooLoud) {
      tooLoud = loud;
      render(current);
    }
  } finally {
    reading = false;
  }
}

setInterval(() => void updateMeters(), 1000 / 30);

// The views, Settings, and the cable setup.

const simpleView = $("#simple");
const advancedView = $("#advanced");
const setupView = $("#setup");
const settingsView = $("#settings");
const testView = $("#test");
const openTest = $<HTMLButtonElement>("#open-test");
const views = $("#views");
const viewName = $("#view-name");
const done = $<HTMLButtonElement>("#done");
const openSettings = $<HTMLButtonElement>("#open-settings");
const settingsPages = $("#settings-pages");
const showGeneral = $<HTMLButtonElement>("#show-general");
const showAppearancePage = $<HTMLButtonElement>("#show-appearance");
let advanced = false;
/** The sub-view open over the main views, if any. */
let subView: HTMLElement | null = null;

/**
 * The selectors and switches are the same elements in both views, moved over.
 * Microphone and output are in the Simple view's bottom bar and the Advanced
 * view's top bar; the preset sits under the status in Simple.
 */
function arrange() {
  const [input, preset, output, switches] = [$("#input"), $("#preset"), $("#output"), $(".switches")];
  if (advanced) {
    $(".top-bar").prepend(input, output, preset);
    $(".top-bar").append(switches);
  } else {
    presetSlot.append(preset);
    $(".bottom-bar").append(input, output, switches);
  }
  $("#show-simple").setAttribute("aria-pressed", String(!advanced));
  $("#show-advanced").setAttribute("aria-pressed", String(advanced));
}

function showView(toAdvanced: boolean) {
  advanced = toAdvanced;
  arrange();
  simpleView.hidden = advanced;
  advancedView.hidden = !advanced;
}

$("#show-simple").addEventListener("click", () => showView(false));
$("#show-advanced").addEventListener("click", () => showView(true));

/** Opens a sub-view in place of the main views, or closes it with `null`. */
function showSubView(view: HTMLElement | null, name = "") {
  const from = subView;
  subView = view;
  arrange();
  simpleView.hidden = view !== null || advanced;
  advancedView.hidden = view !== null || !advanced;
  setupView.hidden = view !== setupView;
  settingsView.hidden = view !== settingsView;
  testView.hidden = view !== testView;
  views.hidden = view !== null;
  settingsPages.hidden = view !== settingsView;
  openSettings.hidden = view !== null;
  openTest.hidden = view !== null;
  viewName.hidden = view === null;
  viewName.textContent = name;
  done.hidden = view === null;
  if (from === setupView && view !== setupView) setup.close();
  // Setup focuses its own step.
  if (view === setupView) return;
  if (view === settingsView) {
    // Settings opens on General.
    showSettingsPage(false);
    $<HTMLElement>("#preset-rows [aria-current] button").focus();
  }
  else if (view === testView) $("#clip-main").focus();
  else if (from === settingsView) openSettings.focus();
  else if (from === testView) openTest.focus();
  else (setupCable.hidden ? mesh : setupCable).focus();
}

/** General or Appearance, in Settings. */
function showSettingsPage(appearance: boolean) {
  $("#settings-general").hidden = appearance;
  $("#settings-appearance").hidden = !appearance;
  showGeneral.setAttribute("aria-pressed", String(!appearance));
  showAppearancePage.setAttribute("aria-pressed", String(appearance));
}
showGeneral.addEventListener("click", () => showSettingsPage(false));
showAppearancePage.addEventListener("click", () => showSettingsPage(true));

/** Listening is asked for only when it changes, as it opens every microphone. */
let listening = false;
const setup = setupGuide(
  setupView,
  $<HTMLElement>("#mesh").querySelector("svg")!,
  (id) => send({ type: "select_input", value: id }),
  (on) => {
    if (on !== listening) void send({ type: "listen_to_inputs", value: on });
    listening = on;
  },
  () => showSubView(null),
);

/** The first start's guide, or with `cableOnly` the cable step alone. */
function showSetup(cableOnly: boolean) {
  if (!current) return;
  showSubView(setupView, "Setup");
  // The guide has Back and Continue in place of Done.
  done.hidden = !cableOnly;
  setup.open(current, cableOnly);
}

openSettings.addEventListener("click", () => {
  showSubView(settingsView, "Settings");
  // Asked each time, as the user can also change it in the system's settings.
  void invoke<boolean>("start_with_computer").then(showAutostart, showAutostartProblem);
});

const autostart = $<HTMLButtonElement>("#autostart");
const autostartProblem = $("#autostart-problem");
function showAutostart(on: boolean) {
  autostart.setAttribute("aria-checked", String(on));
  autostartProblem.hidden = true;
}
function showAutostartProblem(error: unknown) {
  autostartProblem.hidden = false;
  autostartProblem.textContent = `! Could not change this: ${error}`;
}
autostart.addEventListener("click", () => {
  const on = autostart.getAttribute("aria-checked") !== "true";
  void invoke<boolean>("set_start_with_computer", { on }).then(showAutostart, showAutostartProblem);
});
void getVersion().then((version) => ($("#about-version").textContent = version));
$("#open-licenses").addEventListener("click", () => void invoke("open_licenses"));
$("#open-project").addEventListener("click", () => void invoke("open_project_page"));
openTest.addEventListener("click", () => showSubView(testView, "Test"));
const presetCount = () => current?.presets.length ?? 0;
const newPreset = $<HTMLButtonElement>("#new-preset");
newPreset.addEventListener("click", async () => {
  const before = presetCount();
  await send({ type: "create_preset" });
  if (presetCount() > before) succeed(newPreset, "Preset added");
});

/** Import and Export: a cancelled file dialog gives null and changes nothing. */
async function presetFile(button: HTMLElement, command: string, args: Record<string, string>, said: string) {
  const state = await invoke<State | null>(command, args);
  if (!state) return;
  render(state);
  if (!state.preset_problem) succeed(button, said);
}
const importPreset = $<HTMLButtonElement>("#import-preset");
const exportPreset = $<HTMLButtonElement>("#export-preset");
importPreset.addEventListener("click", () => void presetFile(importPreset, "import_preset", {}, "Preset imported"));
exportPreset.addEventListener("click", () => {
  if (current?.preset) void presetFile(exportPreset, "export_preset", { id: current.preset }, "Preset exported");
});

setupCable.addEventListener("click", () => showSetup(true));
/** Leaving Test ends a recording or playback; the clip stays. */
function stopClip() {
  const clip = current?.clip;
  if (subView === testView && (clip?.recording || clip?.playing)) void send({ type: "stop_clip" });
}

// A click shows the check for a moment before the view goes; Esc leaves at once.
let closing = 0;
function closeSubView() {
  clearTimeout(closing);
  closing = 0;
  stopClip();
  showSubView(null);
  // So the check is not still there when Done shows again.
  clearSuccess(done);
}
done.addEventListener("click", () => {
  if (closing) return;
  if (reduced()) return closeSubView();
  stopClip();
  succeed(done, "", false);
  closing = window.setTimeout(closeSubView, 400);
});

// Esc closes Settings, Test or the cable step as Done does, unless something
// inside used it first: a menu, a typed value, new keys or a dialog.
document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || event.defaultPrevented || done.hidden) return;
  if (document.querySelector("dialog[open]")) return;
  event.preventDefault();
  closeSubView();
});

/** While the clip records or plays, its time and waveform move on their own. */
setInterval(async () => {
  const clip = current?.clip;
  if (sending || document.hidden || !(clip?.recording || clip?.playing)) return;
  const state = await invoke<State>("state");
  if (!sending) render(state);
}, 50);
$("#check").addEventListener("click", () => void refresh());

const appWindow = getCurrentWebviewWindow();
$("#minimize").addEventListener("click", () => void appWindow.minimize());
// Closing the window keeps the audio running: Hushy stays in the tray.
$("#close").addEventListener("click", () => void appWindow.close());
document.addEventListener("contextmenu", (event) => event.preventDefault());

// What changed elsewhere: a device gone or back, a restart, or the tray popup.
// A change of this window's own is ahead of it, and renders when it returns.
void appWindow.listen<State>("state", (event) => {
  if (!sending) render(event.payload);
});
// A first start, with no microphone chosen yet, opens the guide.
// The window is created hidden and shown once this has drawn, so it never
// appears half built. A timer shows it anyway if something here fails.
const reveal = () => {
  void appWindow.show().catch(() => {});
  void appWindow.setFocus().catch(() => {});
};
const fallback = window.setTimeout(reveal, 3000);
void invoke<State>("state")
  .then(async (state) => {
    render(state);
    if (state.input === null) showSetup(false);
    await document.fonts.ready;
    // Two frames, so the first paint is done before the window shows.
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  })
  .finally(() => {
    window.clearTimeout(fallback);
    reveal();
  });
