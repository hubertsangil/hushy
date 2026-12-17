import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@fontsource-variable/geist";
import "./tokens.css";
import "./app.css";
import { dropdown, type Option } from "./dropdown";

/** Mirrors the engine's `State`. */
interface State {
  inputs: Option[];
  outputs: Option[];
  input: Option | null;
  output: Option | null;
  status: "idle" | "running" | "failed";
  warning: string | null;
}

type Command = { type: "select_input" | "select_output"; id: string } | { type: "refresh" };

const headline = document.querySelector<HTMLElement>("#headline")!;
const detail = document.querySelector<HTMLElement>("#detail")!;

async function send(command: Command) {
  render(await invoke<State>("send", { command }));
}

const refresh = () => send({ type: "refresh" });
const showInput = dropdown(document.querySelector("#input")!, "Microphone", refresh, (id) =>
  void send({ type: "select_input", id }),
);
const showOutput = dropdown(document.querySelector("#output")!, "Output", refresh, (id) =>
  void send({ type: "select_output", id }),
);

function describe({ inputs, outputs, input, output, status, warning }: State): [string, string] {
  const missing = (device: Option | null, present: Option[]) =>
    device !== null && !present.some((d) => d.id === device.id);

  if (status === "running") {
    const sentence = warning ? `! ${warning}` : `Sound goes to ${output!.name} unchanged`;
    return ["Microphone passing through", sentence];
  }
  if (status === "failed") {
    if (missing(input, inputs)) {
      return ["Microphone disconnected", `! Reconnect ${input!.name} and choose it again, or choose another one below`];
    }
    if (missing(output, outputs)) {
      return ["Output disconnected", `! Reconnect ${output!.name} and choose it again, or choose another one below`];
    }
    return ["Audio could not start", `! ${warning}. Choose another device below`];
  }
  if (input) return ["Choose an output", "Pick where the sound goes to start audio"];
  if (output) return ["Choose a microphone", "Pick the microphone to start audio"];
  return ["Choose your devices", "Pick a microphone and an output to start audio"];
}

function render(state: State) {
  showInput({ options: state.inputs, selected: state.input });
  showOutput({ options: state.outputs, selected: state.output });
  [headline.textContent, detail.textContent] = describe(state);
}

const appWindow = getCurrentWindow();
document.querySelector("#minimize")!.addEventListener("click", () => void appWindow.minimize());
document.querySelector("#close")!.addEventListener("click", () => void appWindow.close());
document.addEventListener("contextmenu", (event) => event.preventDefault());

void invoke<State>("state").then(render);
