import { succeed } from "./success";

/** Mirrors the engine's `ClipState`. */
export interface Clip {
  recording: boolean;
  playing: boolean;
  seconds: number;
  limit_seconds: number;
  position: number;
  peaks: number[];
}

export interface ClipView {
  clip: Clip | null;
  clip_processed: boolean;
  clip_problem: string | null;
  bypass: boolean;
}

export type ClipCommand =
  | { type: "record_clip" | "stop_clip" | "play_clip" | "delete_clip" }
  | { type: "set_clip_processed"; value: boolean };

/** The longest clip, before the engine has said. */
const LIMIT = 30;
/** Bar heights, in px: silence is a dot. */
const LOW = 4;
const HIGH = 168;

const time = (seconds: number) => {
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
};

/** A bar's height for a peak, by loudness: -60 dB and under is a dot. */
const height = (peak: number) => {
  const db = 20 * Math.log10(Math.max(peak, 1e-6));
  return LOW + (HIGH - LOW) * Math.min(1, Math.max(0, (db + 60) / 60));
};

const ICONS = {
  record: `<circle cx="8" cy="8" r="5" fill="currentColor" stroke="none" />`,
  play: `<path d="M5.5 3.5v9l7-4.5z" fill="currentColor" />`,
  stop: `<rect x="4" y="4" width="8" height="8" rx="1" fill="currentColor" stroke="none" />`,
};

/**
 * The Test view: record, play, switch between raw and processed, delete. Every
 * change is a command to the engine; the view only shows what the engine says.
 */
export function clipView(root: HTMLElement, send: (command: ClipCommand) => void) {
  const $ = <T extends HTMLElement = HTMLElement>(selector: string) => root.querySelector<T>(selector)!;
  const sentence = $(".clip-sentence");
  const bars = $(".waveform-bars");
  const playhead = $(".playhead");
  const [at, length] = [$(".clip-at"), $(".clip-length")];
  const [raw, processed] = [$<HTMLButtonElement>("#clip-raw"), $<HTMLButtonElement>("#clip-processed")];
  const main = $<HTMLButtonElement>("#clip-main");
  const again = $<HTMLButtonElement>("#clip-again");
  const remove = $<HTMLButtonElement>("#clip-delete");
  let view: ClipView = { clip: null, clip_processed: true, clip_problem: null, bypass: false };
  let wasRecording = false;

  main.addEventListener("click", () => {
    const { clip } = view;
    if (!clip) send({ type: "record_clip" });
    else if (clip.recording || clip.playing) send({ type: "stop_clip" });
    else send({ type: "play_clip" });
  });
  again.addEventListener("click", () => send({ type: "record_clip" }));
  remove.addEventListener("click", () => {
    send({ type: "delete_clip" });
    main.focus();
  });
  raw.addEventListener("click", () => send({ type: "set_clip_processed", value: false }));
  processed.addEventListener("click", () => send({ type: "set_clip_processed", value: true }));

  function say(next: ClipView) {
    const { clip, clip_problem, bypass } = next;
    if (clip_problem) return `! ${clip_problem}`;
    if (clip?.recording) return `Recording. It stops by itself after ${clip.limit_seconds} seconds.`;
    if (bypass) return "! Bypass is on, so a new recording sounds raw in both.";
    return "Record up to 30 seconds, then switch between raw and processed.";
  }

  function drawWave(clip: Clip | null) {
    const peaks = clip?.peaks ?? [];
    while (bars.children.length < Math.max(peaks.length, 100)) bars.append(document.createElement("span"));
    // A clip at rest shows whole; while it plays or records, the part to come is dim.
    const done = !clip
      ? 0
      : clip.recording
        ? (clip.seconds / clip.limit_seconds) * peaks.length
        : clip.playing
          ? (clip.position / clip.seconds) * peaks.length
          : Infinity;
    [...bars.children].forEach((bar, index) => {
      const span = bar as HTMLElement;
      span.style.height = `${height(peaks[index] ?? 0)}px`;
      span.classList.toggle("played", index < done && index < peaks.length);
    });
    const shown = clip?.recording
      ? clip.seconds / clip.limit_seconds
      : clip?.playing
        ? clip.position / clip.seconds
        : null;
    playhead.hidden = shown === null;
    playhead.style.left = `${(shown ?? 0) * 100}%`;
    at.textContent = time(clip?.recording ? clip.seconds : clip?.playing ? clip.position : 0);
    length.textContent = time(clip && !clip.recording ? clip.seconds : (clip?.limit_seconds ?? LIMIT));
  }

  return function show(next: ClipView) {
    view = next;
    const { clip } = next;
    // A recording that ended with a clip: the button shows a check and dots burst.
    if (wasRecording && clip && !clip.recording && !next.clip_problem) succeed(main, "Clip recorded");
    wasRecording = clip?.recording ?? false;
    sentence.textContent = say(next);
    sentence.classList.toggle("warning", sentence.textContent.startsWith("!"));
    drawWave(clip);
    const versions = next.clip_processed;
    raw.setAttribute("aria-pressed", String(!versions));
    processed.setAttribute("aria-pressed", String(versions));
    const [icon, label] = !clip
      ? (["record", "Record"] as const)
      : clip.recording
        ? (["stop", "Stop recording"] as const)
        : clip.playing
          ? (["stop", "Stop"] as const)
          : (["play", "Play clip"] as const);
    main.setAttribute("aria-label", label);
    main.querySelector("svg")!.innerHTML = ICONS[icon];
    again.hidden = !clip || clip.recording;
    remove.hidden = !clip;
  };
}
