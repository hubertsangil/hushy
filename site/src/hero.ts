import { fader } from "../../ui/fader";
import { meter } from "../../ui/meter";
import { meshMotion } from "../../ui/mesh";
import { play } from "../../ui/sound";

const reduced = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;
const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
const db = (amplitude: number) => 20 * Math.log10(Math.max(amplitude, 1e-4));
const signed = (value: number) => `${value > 0 ? "+" : ""}${value.toFixed(1)} dB`;

/** The window is drawn at the app's own size, 960 by 700, and scaled to the room it has. */
const WINDOW = 960;

/**
 * The sample window in the first panel. It is the app's Simple view, built from the app's own meter and
 * fader, and answers like it, but nothing real runs: a made-up voice (bursts, like speech) and a made-up fan
 * drive the meters and the mesh.
 */
export function hero() {
  const root = document.querySelector<HTMLElement>("#hero-app");
  if (!root) return;
  const holder = root.parentElement!;
  new ResizeObserver(() => holder.style.setProperty("--k", String(holder.clientWidth / WINDOW))).observe(holder);

  const mesh = root.querySelector<HTMLButtonElement>("#hero-mesh")!;
  const muteButton = root.querySelector<HTMLButtonElement>("#hero-mute")!;
  const bypassButton = root.querySelector<HTMLButtonElement>("#hero-bypass")!;
  const title = root.querySelector<HTMLElement>("#hero-title")!;
  const detail = root.querySelector<HTMLElement>("#hero-detail")!;
  const showIn = meter(root.querySelector<HTMLElement>("#hero-in")!, "Input", "No input", { scale: true });
  const showOut = meter(root.querySelector<HTMLElement>("#hero-out")!, "Output", "Silent");
  const motion = meshMotion(mesh.querySelector<SVGSVGElement>("svg.dots")!, reduced);

  let noise = true;
  let mute = false;
  let bypass = false;
  let gain = 0;
  fader(root.querySelector<HTMLElement>("#hero-gain")!, {
    name: "Gain",
    label: "Input gain",
    min: -24,
    max: 24,
    step: 0.5,
    fine: 0.1,
    initial: 0,
    format: signed,
    tick: "0 dB",
    change: (value) => {
      gain = value;
      if (!running) draw(0);
    },
  });

  /** Says in words, not only by inversion, whether a switch is on (ui/main.ts). */
  function showSwitch(button: HTMLButtonElement, on: boolean, off: string, pressed: string) {
    button.setAttribute("aria-pressed", String(on));
    button.classList.toggle("primary", on);
    button.querySelector("span")!.textContent = on ? pressed : off;
  }

  function refresh() {
    const lit = noise && !mute && !bypass;
    mesh.classList.toggle("lit", lit);
    mesh.classList.toggle("muted", mute);
    mesh.classList.toggle("bypass", bypass && !mute);
    mesh.setAttribute("aria-pressed", String(noise));
    showSwitch(muteButton, mute, "Mute", "Muted");
    showSwitch(bypassButton, bypass, "Bypass", "Bypassed");
    // The app's own sentences (ui/status.ts).
    [title.textContent, detail.textContent] = mute
      ? ["Microphone muted", "Apps hear silence. Click Muted to unmute"]
      : bypass
        ? ["Bypass on", "Apps hear your raw microphone. Click Bypassed to return"]
        : [noise ? "Noise cancelling on" : "Noise cancelling off", `Click the mesh to turn it ${noise ? "off" : "on"}`];
    motion.mode(lit ? "lit" : "still");
    if (!running) draw(0);
  }

  mesh.addEventListener("click", () => {
    noise = !noise;
    play(noise ? "power-on" : "power-off");
    refresh();
  });
  muteButton.addEventListener("click", () => {
    mute = !mute;
    play(mute ? "on" : "off");
    refresh();
  });
  bypassButton.addEventListener("click", () => {
    bypass = !bypass;
    play(bypass ? "on" : "off");
    refresh();
  });

  // ---- The made-up signal ----------------------------------------------------
  let running = false;
  let frame = 0;
  let last = 0;

  /** Voice as bursts about every 0.6 s, on a slow swell; the fan is steady with small wobble. */
  function signal(t: number) {
    const burst = Math.max(0, Math.sin(t * Math.PI * 3.3)) ** 2;
    const swell = 0.55 + 0.45 * Math.sin(t * 0.9 + 1);
    const voice = burst * swell * (0.8 + 0.2 * Math.sin(t * 23));
    const fan = 0.018 * (1 + 0.25 * Math.sin(t * 7.1) + 0.2 * Math.sin(t * 13.7));
    return { voice: voice * 0.22, fan };
  }

  function draw(t: number) {
    const { voice, fan } = reduced() ? { voice: 0.12, fan: 0.018 } : signal(t);
    const boost = 10 ** (gain / 20);
    const input = db((voice + fan) * boost);
    const removed = noise && !mute && !bypass ? clamp(db(fan) - db(fan * 0.12), 0, 24) : 0;
    const out = mute ? null : bypass || !noise ? input : db((voice + fan * 0.12) * boost);
    motion.level(input, removed);
    showIn({ db: input, clipped: input > -0.5 });
    showOut(out === null ? { db: -120, clipped: false } : { db: out, clipped: out > -0.5 });
  }

  function loop(now: number) {
    if (!running) return;
    if (!last) last = now;
    draw(now / 1000);
    frame = requestAnimationFrame(loop);
  }

  new IntersectionObserver(([entry]) => {
    if (reduced()) return;
    if (entry.isIntersecting && !running) {
      running = true;
      last = 0;
      frame = requestAnimationFrame(loop);
    } else if (!entry.isIntersecting) {
      running = false;
      cancelAnimationFrame(frame);
    }
  }, { threshold: 0.2 }).observe(root);

  refresh();
  draw(0);
}
