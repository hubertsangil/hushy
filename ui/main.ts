import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@fontsource-variable/geist";
import "./tokens.css";
import "./app.css";
import { dropdown, type Option } from "./dropdown";
import { meter, type Reading } from "./meter";

/** Mirrors the engine's `State`. */
interface State {
  inputs: Option[];
  outputs: Option[];
  input: Option | null;
  output: Option | null;
  status: "idle" | "running" | "failed";
  warning: string | null;
  noise: boolean;
  mute: boolean;
  bypass: boolean;
  cable: Option | null;
  default_mic: boolean;
}

type Command =
  | { type: "select_input" | "select_output"; value: string }
  | { type: "set_noise" | "set_mute" | "set_bypass"; value: boolean }
  | { type: "refresh" };

const $ = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!;

const headline = $("#headline");
const detail = $("#detail");
const mesh = $<HTMLButtonElement>("#mesh");
const setupCable = $<HTMLButtonElement>("#setup-cable");
const otherApps = $("#other-apps");
const mute = $<HTMLButtonElement>("#mute");
const bypass = $<HTMLButtonElement>("#bypass");
let current: State | null = null;
let clipping = false;

async function send(command: Command) {
  render(await invoke<State>("send", { command }));
}

const refresh = () => send({ type: "refresh" });
const showInput = dropdown($("#input"), "Microphone", refresh, (id) =>
  void send({ type: "select_input", value: id }),
);
const showOutput = dropdown($("#output"), "Output", refresh, (id) =>
  void send({ type: "select_output", value: id }),
);

/** The status headline and sentence, and whether the mesh shows noise cancelling at work. */
function describe(state: State): { text: [string, string]; lit: boolean } {
  const { inputs, outputs, input, output, status, warning, noise, cable } = state;
  const missing = (device: Option | null, present: Option[]) =>
    device !== null && !present.some((d) => d.id === device.id);
  const dim = (text: [string, string]) => ({ text, lit: false });

  if (status === "failed") {
    if (missing(input, inputs)) {
      return dim(["Microphone disconnected", `! Reconnect ${input!.name}, or choose another one below`]);
    }
    if (missing(output, outputs)) {
      return dim(["Output disconnected", `! Reconnect ${output!.name}, or choose another one below`]);
    }
    return dim(["Audio could not start", `! ${warning}. Choose another device below`]);
  }
  if (!cable) return dim(["Virtual cable not found", "Apps cannot hear Hushy until you add it"]);
  if (status === "idle") {
    if (input) return dim(["Choose an output", "Pick where the sound goes to start audio"]);
    if (output) return dim(["Choose a microphone", "Pick the microphone to start audio"]);
    return dim(["Choose your devices", "Pick a microphone and an output to start audio"]);
  }
  const [title, sentence] = state.mute
    ? ["Microphone muted", "Apps hear silence. Click Muted to unmute"]
    : state.bypass
      ? ["Bypass on", "Apps hear your raw microphone. Click Bypassed to return"]
      : noise
        ? ["Noise cancelling on", "Click the mesh to turn it off"]
        : ["Noise cancelling off", "Click the mesh to turn it on"];
  const tooLoud = clipping ? "Your microphone is too loud. Lower its level in your sound settings" : null;
  const trouble = warning ?? tooLoud;
  return { text: [title, trouble ? `! ${trouble}` : sentence], lit: noise && !state.mute && !state.bypass };
}

function render(state: State) {
  current = state;
  showInput({ options: state.inputs, selected: state.input });
  showOutput({ options: state.outputs, selected: state.output });
  const { text, lit } = describe(state);
  [headline.textContent, detail.textContent] = text;
  detail.classList.toggle("warning", text[1].startsWith("!"));
  mesh.setAttribute("aria-pressed", String(state.noise));
  mesh.classList.toggle("lit", lit);
  mesh.classList.toggle("muted", state.mute);
  showSwitch(mute, state.mute, "Mute", "Muted");
  showSwitch(bypass, state.bypass, "Bypass", "Bypassed");
  setupCable.hidden = state.cable !== null;
  otherApps.hidden = !(state.default_mic && state.status === "running");
  renderSetup(state);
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

// The level meters.

const showInputLevel = meter($("#input-meter"), "Input", "No input", true);
const showOutputLevel = meter($("#output-meter"), "Output", "Silent", false);
let reading = false;

async function updateMeters() {
  if (reading || document.hidden || !current) return;
  reading = true;
  try {
    const meters = await invoke<{ input: Reading; output: Reading }>("meters");
    const running = current.status === "running";
    const input = showInputLevel(running ? meters.input : null);
    showOutputLevel(running ? meters.output : null);
    // The mesh follows the voice: dim in silence, full from -18 dB up.
    const glow = Math.min(1, Math.max(0, (input.db + 60) / 42));
    mesh.style.setProperty("--mesh-glow", String(0.45 + 0.55 * glow));
    if (input.clipping !== clipping) {
      clipping = input.clipping;
      render(current);
    }
  } finally {
    reading = false;
  }
}

setInterval(() => void updateMeters(), 1000 / 30);

// The cable setup view.

const simpleView = $("#simple");
const setupView = $("#setup");
const viewName = $("#view-name");
const done = $<HTMLButtonElement>("#done");

function showSetup(open: boolean) {
  simpleView.hidden = open;
  setupView.hidden = !open;
  viewName.hidden = !open;
  done.hidden = !open;
  (open ? $("#download") : setupCable.hidden ? mesh : setupCable).focus();
}

function renderSetup({ cable }: State) {
  $("#cable-status").textContent = cable ? `${cable.name} is installed` : "VB-CABLE is not installed";
  $("#cable-icon").innerHTML = cable ? `<path d="m3 8.5 3.5 3.5L13 5" />` : `<path d="m4 4 8 8M12 4l-8 8" />`;
}

setupCable.addEventListener("click", () => showSetup(true));
done.addEventListener("click", () => showSetup(false));
$("#download").addEventListener("click", () => void invoke("open_cable_download"));
$("#check").addEventListener("click", () => void refresh());

const appWindow = getCurrentWindow();
$("#minimize").addEventListener("click", () => void appWindow.minimize());
$("#close").addEventListener("click", () => void appWindow.close());
document.addEventListener("contextmenu", (event) => event.preventDefault());

// What the engine changed on its own: a device gone or back, a restart.
void listen<State>("state", (event) => render(event.payload));
void invoke<State>("state").then(render);
