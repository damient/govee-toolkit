// The latest release comes from the tags of the repository: `desktop-vX.Y.Z` for the desktop app,
// `server-vX.Y.Z` for govee-server. The API of GitHub admits 60 requests an hour from one address.

import { readText, server, writeLocal } from "./prefs.ts";

const REPO = "damient/govee-toolkit";
const DAY_MS = 86_400_000;
const HOUR_MS = 3_600_000;
const TIMEOUT_MS = 8000;

/** `window` receives it when a newer release is known. */
export const AVAILABLE = "studio:available";

export interface Update {
  /** The version that runs. */
  current: string;
  /** The version of the latest release. */
  latest: string;
  /** `true` in the desktop app, `false` with govee-server. */
  desktop: boolean;
  /** The operating system of the server, as Rust names it. */
  os: string;
}

type Version = readonly [number, number, number];

function parse(text: string): Version | null {
  const match = /^(\d+)\.(\d+)\.(\d+)$/u.exec(text);
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null;
}

function newer(a: Version, b: Version): boolean {
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return (a[i] ?? 0) > (b[i] ?? 0);
  }
  return false;
}

export interface Running {
  current: string;
  desktop: boolean;
  os: string;
  prefix: string;
}

/** `null` before the settings load. */
export function running(): Running | null {
  const facts = server();
  if (!facts) return null;
  const desktop = facts.desktop !== null;
  return {
    current: facts.desktop ?? facts.version,
    desktop,
    os: facts.os,
    prefix: desktop ? "desktop-v" : "server-v",
  };
}

/** The highest `X.Y.Z` of the tags that start with `prefix`, or `null` when there is none. Throws when the request fails. */
async function highest(prefix: string): Promise<string | null> {
  const response = await fetch(`https://api.github.com/repos/${REPO}/git/matching-refs/tags/${prefix}`, {
    headers: { Accept: "application/vnd.github+json" },
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  const body: unknown = await response.json();
  if (!Array.isArray(body)) throw new TypeError("unreadable");
  const items: unknown[] = body;
  let best: { text: string; version: Version } | null = null;
  for (const item of items) {
    if (typeof item !== "object" || item === null || !("ref" in item) || typeof item.ref !== "string") continue;
    const text = item.ref.slice(`refs/tags/${prefix}`.length);
    const version = parse(text);
    if (version && (!best || newer(version, best.version))) best = { text, version };
  }
  return best?.text ?? null;
}

function compare(run: Running, latest: string | null): Update | null {
  const have = parse(run.current);
  const last = latest === null ? null : parse(latest);
  if (!have || !last || latest === null || !newer(last, have)) return null;
  return { current: run.current, latest, desktop: run.desktop, os: run.os };
}

let known: Update | null = null;

function remember(update: Update | null): void {
  known = update;
  if (update) window.dispatchEvent(new CustomEvent(AVAILABLE));
}

/** The newer release that the last check found, or `null`. */
export function available(): Update | null {
  return known;
}

/** Ask now. Answers `null` when the running version is the latest. Throws when the request fails. */
export async function check(): Promise<Update | null> {
  const run = running();
  if (!run) throw new Error("no server facts");
  const latest = await highest(run.prefix);
  writeLocal(`update.${run.prefix}`, latest ?? "");
  writeLocal(`update.${run.prefix}.at`, String(Date.now()));
  const update = compare(run, latest);
  remember(update);
  return update;
}

/** One request a day at most. A failure stays silent, and the next hour tries again. */
async function daily(): Promise<void> {
  const run = running();
  if (!run) return;
  const at = Number(readText(`update.${run.prefix}.at`) ?? "0");
  if (Date.now() - at < DAY_MS) {
    const latest = readText(`update.${run.prefix}`);
    remember(compare(run, latest === "" ? null : latest));
    return;
  }
  try {
    await check();
  } catch {
    // Offline, rate-limited or blocked: the check by hand reports it.
  }
}

/** Start the daily check. Call it after the settings load. */
export function watch(): void {
  void daily();
  setInterval(() => void daily(), HOUR_MS);
}
