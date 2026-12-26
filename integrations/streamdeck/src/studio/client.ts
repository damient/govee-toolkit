import { randomUUID } from "node:crypto";

import { type Json, isObject, text } from "./json.ts";

/** A light that does not answer holds `/api/apply` for the length of a scan. */
const TIMEOUT_MS = 30_000;
const PROBE_MS = 2000;
const COOKIE = "studio_access";

/** `code` is the stable code of the error, when the route gives one. */
export class Refused extends Error {
  readonly status: number;
  readonly code: string | null;

  constructor(status: number, body: unknown) {
    const error = isObject(body) ? body : {};
    super(text(error["error"]) ?? `HTTP ${String(status)}`);
    this.name = "Refused";
    this.status = status;
    this.code = text(error["code"]);
  }
}

/** The client of a change that the keys show before its answer: its `applied` event brings nothing new. */
export const APPLIER = `streamdeck-${randomUUID()}`;

const CLIENT = "streamdeck";

export interface Server {
  origin: string;
  cookie: string;
}

async function bodyOf(response: Response): Promise<unknown> {
  const raw = await response.text();
  try {
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

function ask(server: Server, path: string, init: RequestInit, client = CLIENT): Promise<Response> {
  const headers = new Headers(init.headers);
  headers.set("X-Studio-Client", client);
  if (server.cookie !== "") headers.set("Cookie", `${COOKIE}=${server.cookie}`);
  // A redirect would carry the cookie to another server.
  return fetch(`${server.origin}/api${path}`, { ...init, headers, redirect: "error" });
}

/** Throws `Refused` on an HTTP error, and the error of `fetch` when nothing answers. */
export async function call(server: Server, method: string, path: string, body?: Json, client = CLIENT): Promise<Json> {
  const init: RequestInit = { method, signal: AbortSignal.timeout(TIMEOUT_MS) };
  if (body !== undefined) {
    init.body = JSON.stringify(body);
    init.headers = { "Content-Type": "application/json" };
  }
  const response = await ask(server, path, init, client);
  const answer = await bodyOf(response);
  if (!response.ok) throw new Refused(response.status, answer);
  return isObject(answer) ? answer : {};
}

export type Link = "offline" | "code" | "online";

async function probe(server: Server): Promise<Link> {
  try {
    const response = await ask(server, "/access", { signal: AbortSignal.timeout(PROBE_MS) });
    const answer = await bodyOf(response);
    if (!response.ok || !isObject(answer) || typeof answer["granted"] !== "boolean") return "offline";
    return answer["granted"] ? "online" : "code";
  } catch {
    return "offline";
  }
}

export async function find(origins: string[], cookie: string): Promise<{ server: Server | null; link: Link }> {
  for (const origin of origins) {
    const server = { origin, cookie };
    // oxlint-disable-next-line no-await-in-loop -- the first server of the order wins
    const link = await probe(server);
    if (link !== "offline") return { server, link };
  }
  return { server: null, link: "offline" };
}

export async function login(origin: string, code: string): Promise<string> {
  const response = await ask({ origin, cookie: "" }, "/access/login", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ code }),
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!response.ok) throw new Refused(response.status, await bodyOf(response));
  const pair = response.headers
    .getSetCookie()
    .map((cookie) => cookie.split(";", 1)[0] ?? "")
    .find((cookie) => cookie.startsWith(`${COOKIE}=`));
  return pair?.slice(COOKIE.length + 1) ?? "";
}

export async function openEvents(server: Server, signal: AbortSignal): Promise<ReadableStream<Uint8Array>> {
  const late = new AbortController();
  const timer = setTimeout(() => {
    late.abort(new Error("the event stream does not open"));
  }, TIMEOUT_MS);
  // The timer covers the opening alone: `signal` also ends the stream.
  const response = await ask(server, "/events", { signal: AbortSignal.any([signal, late.signal]) }).finally(() => {
    clearTimeout(timer);
  });
  if (!response.ok || response.body === null) throw new Refused(response.status, null);
  return response.body;
}
