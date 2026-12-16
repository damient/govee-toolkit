// `localStorage` keeps the theme for the first paint (index.html) and the layout choices of this screen.

import { Failure, request, send } from "./http.ts";

const PREFIX = "studio.";

export interface Prefs {
  theme: string;
  /** `null` until the user picks a language. */
  language: string | null;
  advanced: boolean;
  /** Colors as `#rrggbb`. */
  favorites: string[];
}

/** The most favorite colors that the server keeps. */
export const FAVORITES = 32;

/** The versions that the server gives with the settings. A client cannot change them. */
export interface Server {
  /** The version of govee-server. */
  version: string;
  /** The version of the govee-toolkit crate in the server. */
  sdk: string;
  /** The version of the desktop app that runs the server, `null` for govee-server. */
  desktop: string | null;
  /** The operating system of the server, as Rust names it: `macos`, `windows`, `linux`. */
  os: string;
  /** True when this client runs on the computer of the server. */
  local: boolean;
  /** False when the server was built with `GOVEE_NO_UPDATE_CHECK`. An older server omits it. */
  updates?: boolean;
  /** The port of the HTTPS listener (`GOVEE_HTTPS_PORT`), `null` without one. An older server omits it. */
  https?: number | null;
}

export function readText(name: string): string | null {
  try {
    return localStorage.getItem(PREFIX + name);
  } catch {
    return null;
  }
}

function keep(name: string, value: string): void {
  try {
    localStorage.setItem(PREFIX + name, value);
  } catch {
    // Private mode or blocked storage.
  }
}

let current: Prefs = { theme: readText("theme") ?? "dark", language: null, advanced: false, favorites: [] };

function isPrefs(value: unknown): value is Prefs {
  if (typeof value !== "object" || value === null) return false;
  return (
    "theme" in value &&
    typeof value.theme === "string" &&
    "language" in value &&
    (value.language === null || typeof value.language === "string") &&
    "advanced" in value &&
    typeof value.advanced === "boolean" &&
    "favorites" in value &&
    Array.isArray(value.favorites) &&
    value.favorites.every((color: unknown) => typeof color === "string")
  );
}

let facts: Server | undefined;

function isServer(value: unknown): value is Server {
  if (typeof value !== "object" || value === null) return false;
  return (
    "version" in value &&
    typeof value.version === "string" &&
    "sdk" in value &&
    typeof value.sdk === "string" &&
    "desktop" in value &&
    (value.desktop === null || typeof value.desktop === "string") &&
    "os" in value &&
    typeof value.os === "string" &&
    "local" in value &&
    typeof value.local === "boolean"
  );
}

/** Milliseconds. `server.json` keeps it: it changes what the server sends to the lights. */
let transitionMs = 0;

/** Milliseconds. The server refuses a longer transition. */
export const TRANSITION_MAX = 3000;

function answer(body: unknown): void {
  if (!isPrefs(body)) throw new Failure("unreadable");
  if ("transition_ms" in body && typeof body.transition_ms === "number") transitionMs = body.transition_ms;
  current = { theme: body.theme, language: body.language, advanced: body.advanced, favorites: body.favorites };
  if ("server" in body && isServer(body.server)) facts = body.server;
  keep("theme", current.theme);
}

/** The versions of the server, once the settings have loaded. */
export function server(): Server | undefined {
  return facts;
}

/** True in the desktop app on the computer of the server. */
export function localDesktop(): boolean {
  return facts !== undefined && facts.desktop !== null && facts.local;
}

/** The preferences as the server last gave them, or the cached theme before `load`. */
export function prefs(): Readonly<Prefs> {
  return current;
}

/** `GET /api/settings`. */
export async function load(): Promise<void> {
  answer(await request("/api/settings"));
}

/** `PUT /api/settings` with the keys to change. `prefs()` gives the change at once. */
export async function save(change: Partial<Prefs>): Promise<void> {
  current = { ...current, ...change };
  keep("theme", current.theme);
  answer(await send("/api/settings", "PUT", JSON.stringify(change)));
}

export function transition(): number {
  return transitionMs;
}

export async function saveTransition(ms: number): Promise<void> {
  transitionMs = ms;
  answer(await send("/api/settings", "PUT", JSON.stringify({ transition_ms: ms })));
}

/** A layout choice of this screen, which stays in this browser: `fallback` when it is missing or unknown. */
export function readLocal<T extends string>(name: string, allowed: readonly T[], fallback: T): T {
  const value = readText(name);
  return allowed.find((option) => option === value) ?? fallback;
}

export function writeLocal(name: string, value: string): void {
  keep(name, value);
}
