import { odometer } from "./odometer";

/** The address of the counter server (worker/). Without one, there is no counter on the page. */
const SERVER: string = import.meta.env.VITE_COUNTER_URL ?? "";
/** The most the server takes at once, and how long clicks are gathered before they are sent. */
const MOST_AT_ONCE = 20;
const GATHER = 3000;
/** What counts: a click on a microphone mesh, which turns noise cancelling on or off. Nothing else does. */
const MESHES = "#hero-mesh, #demo-mesh";

/**
 * The number in the navigation bar: the clicks on the microphone meshes, by all visitors together. A click
 * shows at once and is sent with the next few. Only the number of clicks is sent.
 */
export async function counter() {
  const tally = document.querySelector<HTMLElement>("#tally");
  if (!tally || !SERVER) return;
  const roll = odometer(tally.querySelector<HTMLElement>("[data-total]")!);
  const unit = tally.querySelector<HTMLElement>("[data-unit]")!;
  let total: number | null = null; // not known yet
  let waiting = 0; // clicked here, not sent yet
  let sending = 0;
  let timer = 0;

  const show = () => {
    if (total === null) return;
    const value = total + waiting + sending;
    roll(value, !tally.hidden);
    tally.hidden = false;
    unit.textContent = value === 1 ? "moment of quiet" : "moments of quiet";
    tally.setAttribute("aria-label", `${value.toLocaleString("en")} ${value === 1 ? "click" : "clicks"} on the microphone mesh, by all visitors`);
  };

  /** Asks the server, or adds `n`. Leaves the number as it was when the server does not answer. */
  async function ask(n = 0) {
    try {
      const response = await fetch(SERVER, {
        ...(n ? { method: "POST", body: String(n) } : {}),
        credentials: "omit",
        signal: AbortSignal.timeout(8000),
      });
      const answer = (await response.json()).total;
      if (Number.isSafeInteger(answer) && answer >= 0) total = answer;
    } catch {
      /* offline or over the server's limit: the page works without the counter */
    }
  }

  async function send() {
    timer = 0;
    if (sending || !waiting) return;
    sending = Math.min(waiting, MOST_AT_ONCE);
    waiting -= sending;
    await ask(sending);
    sending = 0;
    show();
    if (waiting) timer = window.setTimeout(send, GATHER);
  }

  const count = () => {
    waiting += 1;
    show();
    timer ||= window.setTimeout(send, GATHER);
  };
  for (const mesh of document.querySelectorAll(MESHES)) mesh.addEventListener("click", count);
  // The last clicks, when the visitor leaves.
  addEventListener("pagehide", () => {
    if (waiting) navigator.sendBeacon(SERVER, String(Math.min(waiting, MOST_AT_ONCE)));
    waiting = 0;
  });

  await ask();
  show();
}
