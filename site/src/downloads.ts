const REPO = "hushy-app/hushy";
/** The only place a download button may point to. */
const FILES = `https://github.com/${REPO}/releases/download/`;
const KEY = "hushy.release";
const HOUR = 3_600_000;
const OS = /Mac/i.test(navigator.userAgent) ? "macos" : /Win/i.test(navigator.userAgent) ? "windows" : "";

interface Release {
  version: string;
  windows: string;
  macos: string;
}

/** Takes from an answer only what passes: a plain version number, and files of this repository's releases. */
function check(value: unknown): Release | null {
  const { version, windows, macos } = (value ?? {}) as Record<string, unknown>;
  if (typeof version !== "string" || !/^\d+\.\d+\.\d+(-[\w.]{1,20})?$/.test(version)) return null;
  const file = (url: unknown, type: string) => {
    if (typeof url !== "string" || !URL.canParse(url)) return "";
    const { href } = new URL(url); // the parsed form: any ../ is already resolved
    return href.startsWith(FILES) && href.endsWith(type) ? href : "";
  };
  return { version, windows: file(windows, ".exe"), macos: file(macos, ".dmg") };
}

/**
 * The latest release. GitHub allows 60 questions an hour from one address, so the answer, or the lack of
 * one, is kept for an hour.
 */
async function latest(): Promise<Release | null> {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "null");
    const age = Date.now() - saved?.at;
    if (age >= 0 && age < HOUR) return check(saved.release);
  } catch {
    /* no storage, or not ours: ask again */
  }
  let release: Release | null = null;
  try {
    const response = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
      credentials: "omit",
      signal: AbortSignal.timeout(8000),
    });
    if (response.ok) {
      const { tag_name, assets } = await response.json();
      const find = (type: string) => assets.find((asset: { name: string }) => asset.name.endsWith(type))?.browser_download_url;
      release = check({ version: String(tag_name).replace(/^v/, ""), windows: find(".exe"), macos: find(".dmg") });
    }
  } catch {
    /* offline, too slow or not what we expect: the buttons keep the releases page */
  }
  try {
    localStorage.setItem(KEY, JSON.stringify({ at: Date.now(), release }));
  } catch {
    /* asked again on the next visit */
  }
  return release;
}

/** Points the download buttons at the files of the latest release, when the release can be read. */
export async function downloads() {
  const links = document.querySelectorAll<HTMLAnchorElement>("[data-download]");
  if (!links.length) return;
  // The visitor's own system gets the filled button.
  if (OS) for (const cta of document.querySelectorAll<HTMLElement>(".cta")) cta.classList.toggle("primary", cta.dataset.os === OS);
  const release = await latest();
  if (!release) return;
  for (const link of links) {
    const file = link.dataset.download === "windows" ? release.windows : release.macos;
    if (file) link.href = file;
  }
  for (const el of document.querySelectorAll("[data-version]")) el.textContent = release.version;
}
