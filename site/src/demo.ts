import { meshMotion } from "../../ui/mesh";
import { play, scrubber } from "../../ui/sound";

/** The same recording twice: as the microphone heard it, and after Hushy's noise removal (see scripts/make-demo-clip.py). */
const CLIPS = { noisy: "demo/noisy.wav", clean: "demo/clean.wav" };
const SPOT_SOUNDS = ["spot-natural", "spot-warm", "spot-clear", "spot-studio"];
/** Where the thumb can go, in % of the pad: tone -100 to 100 across 4 to 96, room 0 to 100 up from 90 to 10. */
const X = { mid: 50, reach: 0.46 };
const Y = { floor: 90, reach: 0.8 };

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
const reduced = () => document.documentElement.dataset.motion === "reduce" || matchMedia("(prefers-reduced-motion: reduce)").matches;
const db = (rms: number) => 20 * Math.log10(Math.max(rms, 1e-5));

function rms(analyser: AnalyserNode, buffer: Float32Array<ArrayBuffer>) {
  analyser.getFloatTimeDomainData(buffer);
  let sum = 0;
  for (const x of buffer) sum += x * x;
  return Math.sqrt(sum / buffer.length);
}

/** A short room: noise that dies away. */
function impulse(context: AudioContext) {
  const length = Math.floor(context.sampleRate * 1.1);
  const buffer = context.createBuffer(2, length, context.sampleRate);
  for (let c = 0; c < 2; c++) {
    const data = buffer.getChannelData(c);
    for (let i = 0; i < length; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / length) ** 3;
  }
  return buffer;
}

export function demo() {
  const root = document.querySelector<HTMLElement>("[data-demo]");
  if (!root) return;
  const $ = <T extends HTMLElement>(selector: string) => root.querySelector<T>(selector)!;
  const playButton = $<HTMLButtonElement>("#demo-play");
  const muteButton = $<HTMLButtonElement>("#demo-mute");
  const meterBar = $<HTMLElement>("#demo-meter");
  const meterEl = meterBar.parentElement!;
  const mesh = $<HTMLButtonElement>("#demo-mesh");
  const status = $("#demo-status");
  const pad = $("#demo-pad");
  const thumb = $("#demo-pad .pad-thumb");
  const spots = [...root.querySelectorAll<HTMLButtonElement>("[data-spot]")];
  const motion = meshMotion(mesh.querySelector<SVGSVGElement>("svg.dots")!, reduced);

  let on = false; // noise cancelling
  let muted = false;
  let tone = 0;
  let room = 0;
  let playing = false;

  // ---- The pad's dots ---------------------------------------------------------
  const svg = pad.querySelector("svg")!;
  // The words sit on the pad; no dot is drawn under them.
  const clear = [
    [4, 120, 72, 168],
    [424, 120, 492, 168],
    [208, 2, 288, 36],
  ];
  const circles: SVGCircleElement[] = [];
  for (let i = 0; i < 24; i++) {
    for (let j = 0; j < 13; j++) {
      const x = 16 + i * 20.17;
      const y = 14 + j * 21.67;
      if (clear.some(([l, t, r, b]) => x > l && x < r && y > t && y < b)) continue;
      const circle = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      circle.setAttribute("cx", x.toFixed(1));
      circle.setAttribute("cy", String(y));
      circle.setAttribute("r", "1.5");
      svg.append(circle);
      circles.push(circle);
    }
  }
  const lit = new Set<SVGCircleElement>();
  function light() {
    const px = ((X.mid + tone * X.reach) / 100) * 496;
    const py = ((Y.floor - room * Y.reach) / 100) * 288;
    const next = new Set(circles.filter((c) => Math.hypot(+c.getAttribute("cx")! - px, +c.getAttribute("cy")! - py) < 44));
    for (const c of lit) if (!next.has(c)) (c.classList.remove("near"), c.setAttribute("r", "1.5"));
    for (const c of next) if (!lit.has(c)) (c.classList.add("near"), c.setAttribute("r", "2.5"));
    lit.clear();
    for (const c of next) lit.add(c);
  }

  // ---- Sound -------------------------------------------------------------------
  let context: AudioContext | null = null;
  let buffers: { noisy: AudioBuffer; clean: AudioBuffer } | null = null;
  let loading: Promise<void> | null = null;
  let sources: AudioBufferSourceNode[] = [];
  let noisyGain: GainNode, cleanGain: GainNode, low: BiquadFilterNode, high: BiquadFilterNode, wet: GainNode, dry: GainNode, master: GainNode;
  let inNoisy: AnalyserNode, inClean: AnalyserNode, out: AnalyserNode;
  const scratch = new Float32Array(1024);

  async function prepare() {
    context ??= new AudioContext();
    if (!loading) {
      const ctx = context;
      loading = (async () => {
        const [noisy, clean] = await Promise.all(
          [CLIPS.noisy, CLIPS.clean].map(async (path) => ctx.decodeAudioData(await (await fetch(`${import.meta.env.BASE_URL}${path}`)).arrayBuffer())),
        );
        buffers = { noisy, clean };
        noisyGain = ctx.createGain();
        cleanGain = ctx.createGain();
        low = new BiquadFilterNode(ctx, { type: "lowshelf", frequency: 250 });
        high = new BiquadFilterNode(ctx, { type: "highshelf", frequency: 3500 });
        const convolver = new ConvolverNode(ctx, { buffer: impulse(ctx) });
        wet = ctx.createGain();
        dry = ctx.createGain();
        master = ctx.createGain();
        inNoisy = new AnalyserNode(ctx, { fftSize: 1024 });
        inClean = new AnalyserNode(ctx, { fftSize: 1024 });
        out = new AnalyserNode(ctx, { fftSize: 1024 });
        noisyGain.connect(low);
        cleanGain.connect(low);
        low.connect(high);
        high.connect(dry).connect(master);
        high.connect(convolver).connect(wet).connect(master);
        master.connect(out).connect(ctx.destination);
        shape();
      })();
    }
    await loading;
    await context.resume();
  }

  /** Puts the controls' values on the sound. */
  function shape() {
    if (!context || !buffers) return;
    const t = context.currentTime;
    const warmth = (tone / 100) * 7; // dB: warm at the left, bright at the right
    low.gain.setTargetAtTime(-warmth, t, 0.03);
    high.gain.setTargetAtTime(warmth, t, 0.03);
    const space = room / 100;
    wet.gain.setTargetAtTime(space * 0.9, t, 0.05);
    dry.gain.setTargetAtTime(1 - space * 0.3, t, 0.05);
    noisyGain.gain.setTargetAtTime(on ? 0 : 1, t, 0.04);
    cleanGain.gain.setTargetAtTime(on ? 1 : 0, t, 0.04);
    master.gain.setTargetAtTime(muted ? 0 : 0.9, t, 0.03);
  }

  function begin() {
    if (!context || !buffers) return;
    const t = context.currentTime + 0.05;
    sources = [
      [buffers.noisy, noisyGain, inNoisy],
      [buffers.clean, cleanGain, inClean],
    ].map(([buffer, gain, tap]) => {
      const source = context!.createBufferSource();
      source.buffer = buffer as AudioBuffer;
      source.loop = true;
      source.connect(gain as GainNode);
      source.connect(tap as AnalyserNode);
      source.start(t); // both clips start on the same sample, so switching never jumps
      return source;
    });
  }

  function end() {
    for (const source of sources) source.stop();
    sources = [];
  }

  async function toggle(want = !playing) {
    if (want === playing) return;
    if (want) {
      playButton.disabled = true;
      try {
        await prepare();
      } finally {
        playButton.disabled = false;
      }
      begin();
      shape();
      requestAnimationFrame(tick);
    } else {
      end();
    }
    playing = want;
    playButton.textContent = playing ? "Stop" : "Play";
    refresh();
  }

  // ---- The meter and the mesh follow the sound -----------------------------------
  let lastMeter = -1;
  function tick() {
    if (!playing) {
      meterBar.style.transform = "scaleX(0)";
      meterEl.setAttribute("aria-valuenow", "-60");
      motion.level(-60, 0);
      lastMeter = -1;
      return;
    }
    const input = db(rms(inNoisy, scratch));
    const clean = db(rms(inClean, scratch));
    motion.level(input, on ? Math.max(0, input - clean) : 0);
    const level = muted ? -60 : db(rms(out, scratch));
    const share = clamp((level + 60) / 60, 0, 1);
    if (Math.abs(share - lastMeter) > 0.004) {
      lastMeter = share;
      meterBar.style.transform = `scaleX(${share.toFixed(3)})`;
      meterEl.setAttribute("aria-valuenow", String(Math.round(level)));
    }
    requestAnimationFrame(tick);
  }

  // ---- Controls ------------------------------------------------------------------
  function refresh() {
    mesh.setAttribute("aria-pressed", String(on));
    mesh.classList.toggle("lit", on);
    status.textContent = on ? "Noise cancelling on" : "Noise cancelling off";
    muteButton.setAttribute("aria-pressed", String(muted));
    motion.mode(on ? "lit" : "still");
    shape();
  }

  playButton.addEventListener("click", () => {
    play(playing ? "off" : "on");
    void toggle();
  });
  mesh.addEventListener("click", () => {
    on = !on;
    play(on ? "power-on" : "power-off");
    // The first press starts the clip, so the visitor hears the change at once.
    if (!playing) void toggle(true);
    refresh();
  });
  muteButton.addEventListener("click", () => {
    muted = !muted;
    play("light");
    refresh();
  });

  function put(nextTone: number, nextRoom: number) {
    tone = clamp(Math.round(nextTone), -100, 100);
    room = clamp(Math.round(nextRoom), 0, 100);
    pad.style.setProperty("--px", String(X.mid + tone * X.reach));
    pad.style.setProperty("--py", String(Y.floor - room * Y.reach));
    for (const spot of spots) {
      const [t, r] = spot.dataset.spot!.split(",").map(Number);
      spot.setAttribute("aria-pressed", String(t === tone && r === room));
    }
    light();
    shape();
  }

  const scrub = scrubber();
  function fromPointer(event: PointerEvent) {
    const box = pad.getBoundingClientRect();
    const fx = (event.clientX - box.left) / box.width;
    const fy = (event.clientY - box.top) / box.height;
    scrub(clamp(fx, 0, 1), 0.7);
    put(((fx * 100 - X.mid) / X.reach), (Y.floor - fy * 100) / Y.reach);
  }
  pad.addEventListener("pointerdown", (event) => {
    pad.setPointerCapture(event.pointerId);
    pad.classList.add("dragging");
    play("grab");
    fromPointer(event);
  });
  pad.addEventListener("pointermove", (event) => {
    if (pad.hasPointerCapture(event.pointerId)) fromPointer(event);
  });
  const release = () => {
    if (!pad.classList.contains("dragging")) return;
    pad.classList.remove("dragging");
    play("release");
  };
  pad.addEventListener("pointerup", release);
  pad.addEventListener("pointercancel", release);
  pad.addEventListener("keydown", (event) => {
    const step = event.shiftKey ? 20 : 5;
    const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] };
    const move = moves[event.key];
    if (!move) return;
    event.preventDefault();
    put(tone + move[0], room + move[1]);
    scrub((tone + 100) / 200, 0.7);
  });
  for (const [i, spot] of spots.entries()) {
    spot.addEventListener("click", () => {
      const [t, r] = spot.dataset.spot!.split(",").map(Number);
      play(SPOT_SOUNDS[i]);
      put(t, r);
    });
  }

  // Stop when the panel leaves the screen. A fan on a loop should not play to an empty room.
  new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) void toggle(false);
  }, { threshold: 0.1 }).observe(root);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) void toggle(false);
  });

  put(0, 0);
  refresh();
}
