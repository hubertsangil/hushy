// The website's shared counter: one number, the clicks on the microphone mesh by all visitors together.
//   GET  /   -> {"total": 1234}
//   POST /   with a whole number from 1 to 20 as the body adds it, and answers with the new total.
// Only the number is stored. A visitor's IP address is held in memory for the rate limit, and is gone
// after a few minutes.
import { DurableObject } from "cloudflare:workers";

const MOST_AT_ONCE = 20;
/** Each address can add 60 at once, then one more every second. */
const BURST = 60;
const PER_SECOND = 1;
/** Addresses held at one time, so a flood of them cannot fill the memory. */
const MOST_ADDRESSES = 10_000;

export class Counter extends DurableObject {
  buckets = new Map();

  async total() {
    return (await this.ctx.storage.get("total")) ?? 0;
  }

  /** Adds `n` for this address. `null` when the address is over its limit. */
  async add(n, address) {
    if (!this.allow(n, address)) return null;
    const total = (await this.total()) + n;
    await this.ctx.storage.put("total", total);
    return total;
  }

  allow(n, address) {
    const now = Date.now();
    if (this.buckets.size >= MOST_ADDRESSES && !this.buckets.has(address)) {
      for (const [key, bucket] of this.buckets) if (now - bucket.at > (BURST / PER_SECOND) * 1000) this.buckets.delete(key);
      if (this.buckets.size >= MOST_ADDRESSES) return false;
    }
    const bucket = this.buckets.get(address) ?? { left: BURST, at: now };
    bucket.left = Math.min(BURST, bucket.left + ((now - bucket.at) / 1000) * PER_SECOND);
    bucket.at = now;
    this.buckets.set(address, bucket);
    if (bucket.left < n) return false;
    bucket.left -= n;
    return true;
  }
}

/** An IPv6 visitor has a whole /64 to pick addresses from, so the limit is on the /64. */
function network(ip) {
  if (!ip.includes(":")) return ip;
  const [head, tail = ""] = ip.split("::");
  const left = head.split(":").filter(Boolean);
  const right = tail.split(":").filter(Boolean);
  const groups = ip.includes("::") ? [...left, ...Array(Math.max(0, 8 - left.length - right.length)).fill("0"), ...right] : left;
  return groups.slice(0, 4).join(":");
}

export default {
  async fetch(request, env) {
    const origin = request.headers.get("Origin") ?? "";
    if (!env.ALLOWED_ORIGINS.split(",").includes(origin)) return new Response("Forbidden", { status: 403 });
    const answer = (status, body) =>
      Response.json(body, {
        status,
        headers: { "Access-Control-Allow-Origin": origin, Vary: "Origin", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" },
      });
    if (new URL(request.url).pathname !== "/") return answer(404, { error: "not found" });

    const counter = env.COUNTER.get(env.COUNTER.idFromName("site"));
    if (request.method === "GET") return answer(200, { total: await counter.total() });
    if (request.method !== "POST") return answer(405, { error: "method not allowed" });

    // Refused by its length before it is read.
    if (Number(request.headers.get("Content-Length") ?? 99) > 2) return answer(400, { error: "bad request" });
    const body = await request.text();
    const n = /^\d{1,2}$/.test(body) ? Number(body) : 0;
    if (n < 1 || n > MOST_AT_ONCE) return answer(400, { error: "bad request" });
    const total = await counter.add(n, network(request.headers.get("CF-Connecting-IP") ?? ""));
    return total === null ? answer(429, { error: "too many", total: await counter.total() }) : answer(200, { total });
  },
};
