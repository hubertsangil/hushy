// Openverse audio search and download, for sound-design references.
//   node scripts/openverse.mjs search "button click" [--license cc0,by] [--category sound_effect]
//                                      [--length shortest|short|medium|long] [--n 20] [--page 1]
//   node scripts/openverse.mjs get <id> [--out inspo/sounds/openverse]
// Anonymous by default. With OPENVERSE_CLIENT_ID and OPENVERSE_CLIENT_SECRET (environment or .env)
// it sends a bearer token for the higher rate limit.
// Downloads are references only: they are logged in ATTRIBUTION.json and never shipped.
import { readFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join, extname } from "node:path";

const API = "https://api.openverse.org/v1";
const UA = "hushy-sound-tools";

function loadEnv() {
  if (!existsSync(".env")) return;
  for (const line of readFileSync(".env", "utf8").split(/\r?\n/)) {
    const m = line.match(/^\s*([A-Z0-9_]+)\s*=\s*(.*?)\s*$/);
    if (m && !(m[1] in process.env)) process.env[m[1]] = m[2].replace(/^["']|["']$/g, "");
  }
}

function parse(argv) {
  const pos = [];
  const opt = {};
  for (let i = 0; i < argv.length; i++) {
    if (argv[i].startsWith("--")) opt[argv[i].slice(2)] = argv[++i];
    else pos.push(argv[i]);
  }
  return { pos, opt };
}

async function headers() {
  const h = { "User-Agent": UA, Accept: "application/json" };
  const id = process.env.OPENVERSE_CLIENT_ID;
  const secret = process.env.OPENVERSE_CLIENT_SECRET;
  if (!id || !secret) return h;
  const res = await fetch(`${API}/auth_tokens/token/`, {
    method: "POST",
    headers: { "User-Agent": UA, "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({ grant_type: "client_credentials", client_id: id, client_secret: secret }),
  });
  if (!res.ok) throw new Error(`token request failed: ${res.status} ${await res.text()}`);
  h.Authorization = `Bearer ${(await res.json()).access_token}`;
  return h;
}

async function getJson(url) {
  const res = await fetch(url, { headers: await headers() });
  if (!res.ok) throw new Error(`${res.status} ${res.statusText}: ${await res.text()}`);
  return res.json();
}

async function search(query, opt) {
  const p = new URLSearchParams({ q: query, page_size: opt.n ?? "20", page: opt.page ?? "1" });
  if (opt.license) p.set("license", opt.license);
  if (opt.category) p.set("category", opt.category);
  if (opt.length) p.set("length", opt.length);
  const data = await getJson(`${API}/audio/?${p}`);
  console.log(`${data.result_count} results, showing ${data.results.length}\n`);
  for (const r of data.results) {
    const secs = r.duration ? (r.duration / 1000).toFixed(1) + "s" : "?";
    console.log(`${r.id}  ${secs.padStart(6)}  ${r.license}${r.license_version ? " " + r.license_version : ""}  ${r.source}`);
    console.log(`  ${r.title} - ${r.creator ?? "unknown"}`);
    console.log(`  ${r.foreign_landing_url}\n`);
  }
}

async function get(id, opt) {
  const r = await getJson(`${API}/audio/${id}/`);
  const dir = opt.out ?? join("inspo", "sounds", "openverse");
  mkdirSync(dir, { recursive: true });
  const res = await fetch(r.url, { headers: { "User-Agent": UA } });
  if (!res.ok) throw new Error(`download failed: ${res.status} ${r.url}`);
  const ext = r.filetype ? `.${r.filetype}` : extname(new URL(r.url).pathname) || ".bin";
  const file = join(dir, `${id}${ext}`);
  writeFileSync(file, Buffer.from(await res.arrayBuffer()));

  const logPath = join(dir, "ATTRIBUTION.json");
  const log = existsSync(logPath) ? JSON.parse(readFileSync(logPath, "utf8")) : {};
  log[id] = {
    file: `${id}${ext}`,
    title: r.title,
    creator: r.creator,
    creator_url: r.creator_url,
    license: `${r.license}${r.license_version ? " " + r.license_version : ""}`,
    license_url: r.license_url,
    source: r.source,
    landing_url: r.foreign_landing_url,
    url: r.url,
  };
  writeFileSync(logPath, JSON.stringify(log, null, 2) + "\n");
  console.log(`saved ${file}\n${r.title} - ${r.creator ?? "unknown"} (${log[id].license})`);
}

loadEnv();
const { pos, opt } = parse(process.argv.slice(2));
const [cmd, arg] = pos;
try {
  if (cmd === "search" && arg) await search(pos.slice(1).join(" "), opt);
  else if (cmd === "get" && arg) await get(arg, opt);
  else {
    console.error('usage: openverse.mjs search "<query>" [--license cc0,by] [--category sound_effect] [--length short] [--n 20]\n       openverse.mjs get <id> [--out dir]');
    process.exit(2);
  }
} catch (e) {
  console.error(e.message);
  process.exit(1);
}
