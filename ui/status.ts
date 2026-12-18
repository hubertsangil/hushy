import type { Option } from "./dropdown";
import { hotkeyText, type Hotkey } from "./hotkeys";

/** The part of the engine's `State` that says how Hushy is doing. */
export interface StatusState {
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
  /** What the tray icon shows; the engine decides. */
  tray: "on" | "muted" | "bypass" | "error";
  /** Named in the sentences while they work. */
  hotkeys: Hotkey[];
}

/**
 * The status headline and sentence, and whether the mesh shows noise cancelling
 * at work. `tooLoud` says why the voice is too loud, while it is.
 */
export function describe(state: StatusState, tooLoud: string | null = null): { text: [string, string]; lit: boolean } {
  const { inputs, outputs, input, output, status, warning, noise, cable } = state;
  const missing = (device: Option | null, present: Option[]) =>
    device !== null && !present.some((d) => d.id === device.id);
  const dim = (text: [string, string]) => ({ text, lit: false });

  if (status === "failed") {
    if (missing(input, inputs)) {
      return dim(["Microphone disconnected", `! Reconnect ${input!.name}, or choose another one below`]);
    }
    if (missing(output, outputs)) {
      return dim(["Output disconnected", `! Reconnect ${output!.name}, or choose another one in Settings`]);
    }
    return dim(["Audio could not start", `! ${warning}. Choose another device below`]);
  }
  if (!cable) return dim(["Virtual cable not found", "Apps cannot hear Hushy until you add it"]);
  if (status === "idle") {
    if (input) return dim(["Choose an output", "Pick where the sound goes in Settings to start audio"]);
    if (output) return dim(["Choose a microphone", "Pick the microphone to start audio"]);
    return dim(["Choose your devices", "Pick a microphone below and an output in Settings"]);
  }
  const keys = (action: Parameters<typeof hotkeyText>[1]) => hotkeyText(state.hotkeys, action);
  const [muteKeys, bypassKeys, noiseKeys] = [keys("mute"), keys("bypass"), keys("noise")];
  const [title, sentence] = state.mute
    ? ["Microphone muted", `Apps hear silence. ${muteKeys ? `Press ${muteKeys}` : "Click Muted"} to unmute`]
    : state.bypass
      ? ["Bypass on", `Apps hear your raw microphone. ${bypassKeys ? `Press ${bypassKeys}` : "Click Bypassed"} to return`]
      : [
          noise ? "Noise cancelling on" : "Noise cancelling off",
          noiseKeys ? `Click the mesh or press ${noiseKeys}` : `Click the mesh to turn it ${noise ? "off" : "on"}`,
        ];
  const trouble = warning ?? tooLoud;
  return { text: [title, trouble ? `! ${trouble}` : sentence], lit: noise && !state.mute && !state.bypass };
}
