import { Channel, invoke } from "@tauri-apps/api/core";
import { CABLE, MAC } from "./cable";
import type { Option } from "./dropdown";
import { hotkeyText, type Hotkey } from "./hotkeys";
import { reduced } from "./glide";
import { burst, succeed } from "./success";

/** The part of the engine's `State` that Setup shows. */
export interface SetupState {
  inputs: Option[];
  input: Option | null;
  cable: Option | null;
  default_mic: boolean;
  noise: boolean;
  hands_free: string[];
  equalizer_apo: boolean;
  hotkeys: Hotkey[];
}

/** Mirrors the engine's `InputLevel`. */
interface InputLevel {
  id: string;
  rate: number | null;
  meter: { db: number; clipped: boolean };
}

type Step = "microphone" | "cable" | "ready";

/** Mirrors `blackhole::Progress`. */
type Progress = "downloading" | "installing";
/** Mirrors `blackhole::Failure`. */
type Failure = { kind: "cancelled" } | { kind: "failed"; message: string };

/** How long after an install the new device may take to show before Setup says so. */
const LOAD_WAIT = 5000;

/** The cable's end that apps record from, which is never a microphone to pick. */
const isCableMic = (mic: Option) => mic.name.startsWith("CABLE Output") || mic.name.startsWith("BlackHole");

/** How fast a row's level drops, in dB a second; it rises at once. */
const FALL = 30;

export interface SetupView {
  /**
   * The first start's guide, with the cable step only while the cable is
   * missing; or, with `cableOnly`, the cable step alone.
   */
  open(state: SetupState, cableOnly: boolean): void;
  /** Stops listening to the microphones. */
  close(): void;
  render(state: SetupState): void;
  /** Whether the guide shows, rather than the cable step alone. */
  guiding(): boolean;
}

/**
 * Setup (`setup-microphone.png`, `setup-cable.png`, `setup-ready.png`) in
 * `root`. `select` picks the microphone, `listen` turns listening to all
 * microphones on or off, and `finish` leaves Setup.
 */
export function setupView(
  root: HTMLElement,
  mesh: SVGElement,
  select: (id: string) => Promise<unknown>,
  listen: (on: boolean) => void,
  finish: () => void,
): SetupView {
  const $ = <T extends HTMLElement = HTMLElement>(selector: string) => root.querySelector<T>(selector)!;
  const panes: Record<Step, HTMLElement> = {
    microphone: $("#step-microphone"),
    cable: $("#step-cable"),
    ready: $("#step-ready"),
  };
  const rows = $("#mic-rows");
  const back = $<HTMLButtonElement>("#setup-back");
  const next = $<HTMLButtonElement>("#setup-next");
  $("#ready-mesh").append(mesh.cloneNode(true));
  const download = $<HTMLButtonElement>("#download");
  const problem = $("#cable-problem");
  /** What the cable button shows while BlackHole installs, or null. */
  let installing: Progress | null = null;
  /** Whether the cable showed as installed at the last render; null until Setup opens. */
  let hadCable: boolean | null = null;

  if (MAC) {
    $("#cable-steps").innerHTML = [
      "Click Install BlackHole.",
      "Type your Mac password when macOS asks.",
    ]
      .map(
        (text, i) =>
          `<li class="type-label"><span class="step-number type-caption" aria-hidden="true">${i + 1}</span>${text}</li>`,
      )
      .join("");
    $("#cable-credit").textContent =
      "BlackHole is free, open-source software by Existential Audio (GPL-3.0). Hushy downloads it from existential.audio when you click Install.";
  }

  let state: SetupState | null = null;
  let steps: Step[] = [];
  let step = 0;
  let marked = -1; // the last step whose mark has filled, so a mark fills once
  let cableOnly = false;
  /** The microphone picked here, which is chosen on Continue. */
  let picked: string | null = null;
  /** What each row's level shows, in dB, and when it was last updated. */
  const shown = new Map<string, number>();
  let shownAt = performance.now();
  let polling: number | null = null;

  const mics = () => (state?.inputs ?? []).filter((mic) => !isCableMic(mic));

  function show() {
    const current = cableOnly ? "cable" : steps[step];
    for (const [name, pane] of Object.entries(panes)) pane.hidden = name !== current;
    root.classList.toggle("alone", cableOnly);
    $("#step-marks").hidden = cableOnly;
    $("#setup-buttons").hidden = cableOnly;
    $(".marks").innerHTML = steps
      .map((_, i) => {
        const classes = [i <= step ? "reached" : "", i <= step && i > marked && i > 0 ? "arrived" : ""];
        return `<span class="${classes.join(" ").trim()}"></span>`;
      })
      .join("");
    marked = Math.max(marked, step);
    $("#step-count").textContent = `Step ${step + 1} of ${steps.length}`;
    back.hidden = step === 0;
    next.textContent = current === "ready" ? "Start using Hushy" : "Continue";
    const listening = !cableOnly && current === "microphone";
    listen(listening);
    if (listening && polling === null) polling = window.setInterval(() => void updateLevels(), 1000 / 30);
    if (!listening && polling !== null) {
      window.clearInterval(polling);
      polling = null;
    }
    if (!listening) {
      silentSince = null;
      $("#mic-silent").hidden = true;
    }
    if (state) render(state);
  }

  function focusStep() {
    const current = cableOnly ? "cable" : steps[step];
    if (current === "microphone") (rows.querySelector<HTMLElement>("[tabindex='0']") ?? next).focus();
    else if (current === "cable") download.focus();
    else next.focus();
  }

  function renderRows(state: SetupState) {
    const list = mics();
    if (picked === null || !list.some((mic) => mic.id === picked)) {
      picked = list.find((mic) => mic.id === state.input?.id)?.id ?? list[0]?.id ?? null;
    }
    const ids = list.map((mic) => mic.id).join("\n");
    if (rows.dataset.ids !== ids) {
      const focused = rows.contains(document.activeElement);
      rows.dataset.ids = ids;
      rows.replaceChildren(
        ...list.map((mic) => {
          const row = document.createElement("button");
          row.type = "button";
          row.className = "mic-row";
          row.setAttribute("role", "radio");
          row.dataset.id = mic.id;
          row.innerHTML = `
            <span class="radio" aria-hidden="true"></span>
            <span class="mic-text">
              <span class="type-label"></span>
              <span class="type-caption"></span>
            </span>
            <span class="row-level" aria-hidden="true"><span></span></span>`;
          row.querySelector(".type-label")!.textContent = mic.name;
          row.addEventListener("click", () => pick(mic.id));
          return row;
        }),
      );
      if (focused) rows.querySelector<HTMLElement>(`[data-id="${CSS.escape(picked ?? "")}"]`)?.focus();
    }
    for (const row of rows.querySelectorAll<HTMLElement>(".mic-row")) {
      const on = row.dataset.id === picked;
      row.setAttribute("aria-checked", String(on));
      row.tabIndex = on ? 0 : -1;
      const handsFree = state.hands_free.includes(row.dataset.id!);
      const detail = row.querySelector(".type-caption")!;
      if (handsFree) detail.textContent = "Bluetooth hands-free, low quality";
    }
    $("#no-mics").hidden = list.length > 0;
    $("#apo-note").hidden = !state.equalizer_apo;
    next.disabled = picked === null;
  }

  function pick(id: string) {
    picked = id;
    if (state) renderRows(state);
    for (const row of rows.querySelectorAll(".mic-row")) row.classList.remove("picked");
    const row = rows.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`);
    row?.classList.add("picked");
    row?.focus();
  }

  rows.addEventListener("keydown", (event) => {
    const move = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
    if (move === undefined) return;
    event.preventDefault();
    const list = mics();
    const at = list.findIndex((mic) => mic.id === picked);
    const to = list[(at + move + list.length) % list.length];
    if (to) pick(to.id);
  });

  /** Digital silence from every microphone for this long means no permission. */
  const SILENT_AFTER = 2500;
  let silentSince: number | null = null;

  function noteSilence(levels: InputLevel[], now: number) {
    const silent = levels.length > 0 && levels.every((l) => l.meter.db <= -110);
    if (!silent) silentSince = null;
    else silentSince ??= now;
    $("#mic-silent").hidden = silentSince === null || now - silentSince < SILENT_AFTER;
  }

  $("#open-privacy").addEventListener("click", () => void invoke("open_microphone_settings"));

  async function updateLevels() {
    if (document.hidden) return;
    const levels = await invoke<InputLevel[]>("input_levels");
    const now = performance.now();
    noteSilence(levels, now);
    const fallen = (FALL * (now - shownAt)) / 1000;
    shownAt = now;
    for (const row of rows.querySelectorAll<HTMLElement>(".mic-row")) {
      const id = row.dataset.id!;
      const level = levels.find((l) => l.id === id);
      const db = Math.max(level?.meter.db ?? -120, (shown.get(id) ?? -120) - fallen);
      shown.set(id, db);
      const width = Math.min(1, Math.max(0, (db + 60) / 60));
      row.querySelector<HTMLElement>(".row-level span")!.style.transform = `scaleX(${width})`;
      const detail = row.querySelector(".type-caption")!;
      if (level?.rate && !state?.hands_free.includes(id)) {
        detail.textContent = `${Number((level.rate / 1000).toFixed(1))} kHz`;
      }
    }
  }

  function renderCable({ cable }: SetupState) {
    $("#cable-status").textContent = cable ? `${cable.name} is installed` : `${CABLE.name} is not installed`;
    const icon = $("#cable-icon");
    icon.innerHTML = cable
      ? `<path d="m3 8.5 3.5 3.5L13 5" pathLength="1" />`
      : `<path d="m4 4 8 8M12 4l-8 8" />`;
    // The cable just appeared: the check draws itself and dots burst from the
    // card's icon, the install button shows a check, and screen readers hear it.
    if (cable && hadCable === false) {
      icon.classList.remove("arrived");
      void icon.getBoundingClientRect();
      icon.classList.add("arrived");
      $(".card").classList.remove("glow");
      void $(".card").offsetWidth;
      $(".card").classList.add("glow");
      if (!reduced()) burst(icon as unknown as HTMLElement);
      succeed(download, `${cable.name} is installed`);
    }
    hadCable = cable !== null;
    if (cable) showProblem(null);
    download.disabled = installing !== null;
    const label = !MAC
      ? "Open download page"
      : installing === "downloading"
        ? "Downloading…"
        : installing === "installing"
          ? "Installing…"
          : problem.hidden
            ? "Install BlackHole"
            : "Try again";
    // Only the label's text is replaced, so a success check on the button stays.
    const text = download.firstChild;
    if (text?.nodeType === Node.TEXT_NODE) text.nodeValue = label;
    else download.prepend(label);
  }

  function showProblem(text: string | null) {
    problem.hidden = text === null;
    problem.textContent = text === null ? "" : `! ${text}`;
  }

  /** Downloads and installs BlackHole; the watch loop then finds it. */
  async function install() {
    const progress = new Channel<Progress>();
    progress.onmessage = (stage) => {
      installing = stage;
      if (state) renderCable(state);
    };
    installing = "downloading";
    showProblem(null);
    if (state) renderCable(state);
    try {
      await invoke("install_cable", { progress });
      window.setTimeout(() => {
        if (state && !state.cable) {
          showProblem("BlackHole is installed, but macOS has not loaded it yet. Restart your Mac if it does not show");
          renderCable(state);
        }
      }, LOAD_WAIT);
    } catch (error) {
      const failure = error as Failure;
      if (failure.kind !== "cancelled") showProblem(failure.kind === "failed" ? failure.message : String(error));
    } finally {
      installing = null;
      if (state) renderCable(state);
    }
  }

  download.addEventListener("click", () => {
    if (MAC) void install();
    else void invoke("open_cable_download");
  });

  function renderReady(state: SetupState) {
    const cableMic = state.inputs.find(isCableMic);
    const ready = state.cable !== null;
    $("#ready-heading").textContent = ready ? "You are ready" : "Almost ready";
    $("#ready-sentence").textContent = !ready
      ? "! Apps cannot hear Hushy until you add the virtual cable"
      : state.default_mic
        ? "Apps using the default microphone hear Hushy. In the others, choose this one once:"
        : "In each app, choose this microphone once:";
    const name = $("#ready-cable");
    name.hidden = !ready;
    name.textContent = cableMic?.name ?? CABLE.mic;
    const keys = hotkeyText(state.hotkeys, "noise");
    const [now, change] = state.noise ? ["starts on", "off"] : ["is off", "on"];
    $("#ready-noise").textContent = keys
      ? `Noise cancelling ${now}. ${keys} turns it ${change}.`
      : `Noise cancelling ${now}. Click the mesh to turn it ${change}.`;
  }

  /** Arriving at "You are ready" with the cable in place: dots burst from the mesh. */
  function celebrate() {
    if (steps[step] !== "ready" || !state?.cable || reduced()) return;
    burst($("#ready-mesh"));
  }

  function render(latest: SetupState) {
    state = latest;
    renderRows(latest);
    renderCable(latest);
    renderReady(latest);
  }

  back.addEventListener("click", () => {
    step = Math.max(0, step - 1);
    show();
    focusStep();
  });

  next.addEventListener("click", async () => {
    if (steps[step] === "microphone" && picked !== null && picked !== state?.input?.id) {
      await select(picked);
    }
    if (step === steps.length - 1) {
      finish();
      return;
    }
    step += 1;
    show();
    focusStep();
    celebrate();
  });

  return {
    open(state, only) {
      cableOnly = only;
      // Fixed while the guide shows, so the step count never jumps.
      steps = state.cable ? ["microphone", "ready"] : ["microphone", "cable", "ready"];
      step = 0;
      marked = -1;
      hadCable = null;
      picked = null;
      if (installing === null) showProblem(null);
      render(state);
      show();
      focusStep();
    },
    close() {
      cableOnly = false;
      steps = [];
      listen(false);
      if (polling !== null) window.clearInterval(polling);
      polling = null;
    },
    render,
    guiding: () => steps.length > 0 && !cableOnly,
  };
}
