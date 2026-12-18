// The splash: the brand animation (brand/motion, "Wave") over the window each
// time Hushy opens, which is also what comes before the first-start guide. Dots
// fly in, stretch into a waveform, fall silent on a flat line, swirl into the
// mic mesh, and the wordmark pops in. A click or Enter, Space or Esc skips it.
// Reduce motion shows the finished lockup, fading in and out.
import lottie, { type AnimationItem } from "lottie-web/build/player/lottie_light";
// Drawn in white; app.css paints it in the theme's text color, so it follows the theme live.
import animationUrl from "./splash/hushy-wave-white.json?url";
import { reduced } from "./glide";

/** How long the finished lockup stays when it does not move, and after the animation ends. */
const HOLD_MS = 900;
const AFTER_MS = 250;
/** Matches `.splash` in app.css. */
const FADE_MS = 250;

/** Plays the splash over `.window`; the window cannot be reached until it is gone. */
export function playSplash() {
  const root = document.getElementById("splash");
  const win = document.querySelector<HTMLElement>(".window");
  // The address can turn it off, as in `/?splash=off`, for the browser stand-in.
  if (!root || !win || new URLSearchParams(location.search).get("splash") === "off") {
    root?.remove();
    return;
  }
  win.inert = true;
  root.focus({ preventScroll: true });

  let animation: AnimationItem | null = null;
  let leaving = false;
  let timer = 0;

  const finish = () => {
    if (leaving) return;
    leaving = true;
    clearTimeout(timer);
    document.removeEventListener("keydown", onKey);
    win.inert = false;
    root.classList.add("leaving");
    const remove = () => {
      animation?.destroy();
      root.remove();
    };
    root.addEventListener("transitionend", remove, { once: true });
    setTimeout(remove, FADE_MS + 100);
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Escape" || event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      finish();
    }
  };
  document.addEventListener("keydown", onKey);
  root.addEventListener("pointerdown", (event) => {
    // The strip along the top is for moving the window.
    if (!(event.target as HTMLElement).closest(".splash-drag")) finish();
  });

  fetch(animationUrl)
    .then((response) => response.json())
    .then((data: object) => {
      if (leaving) return;
      const still = reduced();
      animation = lottie.loadAnimation({
        container: root.querySelector<HTMLElement>(".splash-art")!,
        renderer: "svg",
        loop: false,
        autoplay: !still,
        animationData: data,
      });
      root.classList.add("ready");
      if (still) {
        animation.goToAndStop(animation.totalFrames - 1, true);
        timer = window.setTimeout(finish, HOLD_MS);
      } else {
        animation.addEventListener("complete", () => {
          timer = window.setTimeout(finish, AFTER_MS);
        });
      }
    })
    .catch(finish);
}
