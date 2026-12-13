// The anonymous statistics of Studio: `docs/stats.md`. govee-server keeps the events and sends them.

import { Failure, request, send } from "./http.ts";
import { language } from "./i18n.ts";
import { server } from "./prefs.ts";

/** A session ends after this long with no event. */
const IDLE_MS = 10 * 60 * 1000;
/** A run of the page reports this many distinct errors at most. */
const ERRORS_MAX = 50;
/** The events that wait for the answer of `GET /api/sts`. */
const WAITING_MAX = 20;

interface Fault {
  src: "ui";
  msg: string;
  stack?: string;
  at?: string;
}

interface Event {
  sid: string;
  t: number;
  k: "view" | "focus" | "error";
  p: string;
  lang: string;
  err?: Fault;
}

let sid = "";
let last = 0;
/** The route of the screen, with no ID of a light or a room. */
let here = "/";
/** The address of the last `view`: a new drawing of the same screen is no new view. */
let shown: string | null = null;
const seen = new Set<string>();
/** `null` until the server answers. A debug build of the server sends nothing, and answers `sending: false`. */
let sending: boolean | null = null;
const waiting: Event[] = [];

/** Takes an answer of `GET` or `PUT /api/sts`. With the statistics off, the page posts nothing. */
export function statsState(body: unknown): void {
  const on = typeof body === "object" && body !== null && "on" in body && "sending" in body && body.on === true && body.sending === true;
  sending = on;
  const events = waiting.splice(0);
  if (on && events.length > 0) post(events);
}

function onOf(body: unknown): boolean {
  if (typeof body !== "object" || body === null || !("on" in body) || typeof body.on !== "boolean") throw new Failure("unreadable");
  return body.on;
}

/** The switch of the statistics, as the server holds it. */
export async function statsOn(): Promise<boolean> {
  return onOf(await request("/api/sts"));
}

/** Sets the switch of the statistics, and gives the value that the server holds. */
export async function setStats(on: boolean): Promise<boolean> {
  const body = await send("/api/sts", "PUT", JSON.stringify({ on }));
  statsState(body);
  return onOf(body);
}

/** `randomUUID` needs a secure context: a phone reaches Studio over plain HTTP on the network. */
function newSid(): string {
  if (typeof crypto.randomUUID === "function") return crypto.randomUUID();
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function session(now: number): string {
  if (sid === "" || now - last > IDLE_MS) sid = newSid();
  last = now;
  return sid;
}

const ROOTS = /(?:[A-Za-z]:)?(?:\/Users\/|\/home\/|\\Users\\)[^/\\\s"')]+/gu;
const MAC = /(?<![\w:])[0-9A-Fa-f]{2}(?::[0-9A-Fa-f]{2}){5}(?:(?::[0-9A-Fa-f]{2}){2})?(?![\w:])/gu;
const IPV4 = /(?<![\w.])(?:\d{1,3}\.){3}\d{1,3}(?!\.?\w)/gu;
const IPV6 = /(?<![\w:])(?:[0-9A-Fa-f]{0,4}:){2,7}[0-9A-Fa-f]{0,4}(?![\w:])/gu;

/** The home folder becomes `~`, an IP address `<ip>` and a MAC address `<mac>`. */
export function scrub(text: string): string {
  return text
    .replaceAll(ROOTS, "~")
    .replaceAll(MAC, "<mac>")
    .replaceAll(IPV4, "<ip>")
    .replaceAll(IPV6, (match) => (match.includes("::") || match.split(":").length === 8 ? "<ip>" : match));
}

function post(events: Event[]): void {
  const body = JSON.stringify({
    ua: navigator.userAgent,
    shell: typeof server()?.desktop === "string" ? "desktop" : "browser",
    wd: navigator.webdriver,
    events,
  });
  // The server can be gone: the event goes, and the user sees nothing.
  fetch("/api/sts/events", { method: "POST", headers: { "Content-Type": "application/json" }, body, keepalive: true }).catch(
    () => null,
  );
}

function record(k: Event["k"], err?: Fault): void {
  const t = Date.now();
  const event: Event = { sid: session(t), t, k, p: here, lang: language() };
  if (err) event.err = err;
  if (sending === true) post([event]);
  else if (sending === null && waiting.length < WAITING_MAX) waiting.push(event);
}

/** A screen opened. `route` is its path with a fixed token in place of an ID. */
export function viewed(route: string): void {
  here = route;
  const address = location.pathname;
  if (address === shown) return;
  shown = address;
  record("view");
}

/** The path and the line of `file`, with no origin. */
function place(file: string, line: number): string | undefined {
  if (file === "") return undefined;
  try {
    return `${new URL(file).pathname}:${line}`;
  } catch {
    return `${file}:${line}`;
  }
}

function messageOf(error: unknown, fallback: string): string {
  if (error instanceof Error) return `${error.name}: ${error.message}`;
  if (typeof error === "string" && error !== "") return error;
  return fallback;
}

function fault(error: unknown, fallback: string, at?: string): void {
  const message = scrub(messageOf(error, fallback));
  if (seen.has(message) || seen.size >= ERRORS_MAX) return;
  seen.add(message);
  const err: Fault = { src: "ui", msg: message };
  if (error instanceof Error && error.stack !== undefined && error.stack !== "") err.stack = scrub(error.stack);
  if (at !== undefined) err.at = scrub(at);
  record("error", err);
}

let started = false;

/** Reports a return to the window and the errors of the page. Call it once. */
export function startStats(): void {
  if (started) return;
  started = true;
  request("/api/sts").then(statsState, () => {
    statsState(null);
  });
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && shown !== null) record("focus");
  });
  addEventListener("error", (event) => {
    fault(event.error, event.message, place(event.filename, event.lineno));
  });
  addEventListener("unhandledrejection", (event) => {
    fault(event.reason, "unhandled rejection");
  });
}
