// `npm run dev:mock`: answer `/api` from the fixtures in `mock/api/`, with no govee-server and no light.
// The fixtures hold invented lights and rooms. A write changes nothing, except the settings, which stay in memory.

import { existsSync, readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { extname, join, normalize } from "node:path";
import { icon } from "./icons.ts";
import { translate } from "./names.ts";

const API = join(import.meta.dirname, "api");

const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".webmanifest": "application/manifest+json",
  ".txt": "text/plain",
};

type Json = Record<string, unknown>;

const isJson = (value: unknown): value is Json => typeof value === "object" && value !== null;

function fixture(name: string): unknown {
  const file = join(API, `${name}.json`);
  return existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : undefined;
}

function table(name: string): Json {
  const value = fixture(name);
  if (!isJson(value)) throw new Error(`mock/api/${name}.json: an object is expected`);
  return value;
}

const statuses = table("devices/status");
const devices = table("devices");
const skuOf = (id: string): string | undefined => {
  const list = Array.isArray(devices["devices"]) ? (devices["devices"] as unknown[]) : [];
  const found = list.find((item) => isJson(item) && item["id"] === id);
  return isJson(found) && typeof found["sku"] === "string" ? found["sku"] : undefined;
};
let settings = table("settings");

function json(response: ServerResponse, body: unknown, status = 200): void {
  response.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store" });
  response.end(JSON.stringify(body));
}

function sent(incoming: IncomingMessage): Promise<unknown> {
  return new Promise((resolve) => {
    const chunks: Buffer[] = [];
    incoming.on("data", (chunk: Buffer) => {
      chunks.push(chunk);
    });
    incoming.on("end", () => {
      try {
        resolve(JSON.parse(Buffer.concat(chunks).toString("utf8")));
      } catch {
        resolve(null);
      }
    });
  });
}

/** The answer of a GET, or `undefined` for a path that no fixture covers. */
function read(path: string): unknown {
  const device = /^devices\/([^/]+)\/(status|scenes)$/u.exec(path);
  if (device !== null) {
    const id = decodeURIComponent(device[1] ?? "");
    if (device[2] === "status") return statuses[id] ?? { code: "unknown_device", online: false, reason: "mock" };
    return fixture("devices/scenes-H6022") ?? { scenes: [] };
  }
  if (path === "settings") return settings;
  return fixture(path.replaceAll("/", "-"));
}

async function api(incoming: IncomingMessage, response: ServerResponse, path: string): Promise<void> {
  if (path === "events") {
    response.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store" });
    response.write("retry: 250\n\n");
    return;
  }
  const art = /^devices\/([^/]+)\/scenes\/(\d+)\/icon$/u.exec(path);
  if (art !== null) {
    await icon(response, skuOf(decodeURIComponent(art[1] ?? "")), art[2] ?? "");
    return;
  }
  if (incoming.method === "GET") {
    const answer = read(path);
    if (answer === undefined) console.log(`mock: no fixture for GET /api/${path}`);
    const language = typeof settings["language"] === "string" ? settings["language"] : "en";
    json(response, translate(answer ?? {}, language), answer === undefined ? 404 : 200);
    return;
  }
  const change = await sent(incoming);
  if (path === "settings" && isJson(change)) {
    settings = { ...settings, ...change };
    json(response, settings);
    return;
  }
  // A press of a basic scene answers the player as it is, and sends to no light.
  if (/^basic-scenes\/[^/]+\/play$/u.test(path)) {
    const players: unknown = table("players")["players"];
    const player: unknown = Array.isArray(players) ? (players as unknown[])[0] : {};
    json(response, { player, devices: [] });
    return;
  }
  json(response, read(path) ?? {});
}

async function asset(response: ServerResponse, dist: string, path: string): Promise<void> {
  const name = normalize(path).replace(/^(\.\.[/\\])+/u, "");
  try {
    const data = await readFile(join(dist, name));
    response.writeHead(200, { "Content-Type": TYPES[extname(name)] ?? "application/octet-stream", "Cache-Control": "no-store" });
    response.end(data);
  } catch {
    response.writeHead(404);
    response.end();
  }
}

/** Answer `incoming` from the fixtures or from `dist`. `page` adds the reload script to an HTML answer. */
export function mock(incoming: IncomingMessage, response: ServerResponse, dist: string, page: (html: string) => string): void {
  const path = new URL(incoming.url ?? "/", "http://mock").pathname;
  if (path.startsWith("/api/")) {
    void api(incoming, response, path.slice(5));
    return;
  }
  // govee-server answers `index.html` for a path with no dot.
  if (path === "/" || !path.includes(".")) {
    void readFile(join(dist, "index.html"), "utf8").then(
      (html) => {
        response.writeHead(200, { "Content-Type": TYPES[".html"] ?? "", "Cache-Control": "no-store" });
        response.end(page(html));
      },
      () => {
        response.writeHead(404);
        response.end();
      },
    );
    return;
  }
  void asset(response, dist, path);
}
