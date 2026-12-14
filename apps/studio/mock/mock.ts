// `npm run dev:mock`. A write changes nothing, except the settings, which stay in memory.

import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { extname, join, normalize } from "node:path";
import type { Duplex } from "node:stream";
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

// The colors of a sunset, from the floor to the ceiling of the room: orange, pink, then violet.
const SUNSET: [number, number, number][] = [
  [255, 106, 0],
  [255, 61, 110],
  [168, 58, 237],
];

function sunset(z: number): number[] {
  const t = Math.min(Math.max(z / 2.4, 0), 1) * (SUNSET.length - 1);
  const i = Math.min(Math.floor(t), SUNSET.length - 2);
  const a = SUNSET[i] ?? [0, 0, 0];
  const b = SUNSET[i + 1] ?? a;
  return a.map((value, k) => Math.round(value + ((b[k] ?? value) - value) * (t - i)));
}

/** One `GSF1` frame of the preview: each pixel of room-1 takes the color of a sunset at its height. */
function frame(): Buffer {
  const pixels = table("stages/room-1/pixels".replaceAll("/", "-"))["pixels"];
  const list = Array.isArray(pixels) ? pixels : [];
  const out = Buffer.alloc(16 + list.length * 3);
  out.write("GSF1", 0, "latin1");
  out.writeDoubleLE(52, 4);
  out.writeUInt32LE(list.length, 12);
  list.forEach((pixel: unknown, index) => {
    const pos: unknown = isJson(pixel) ? pixel["pos"] : undefined;
    const height: unknown = Array.isArray(pos) ? pos[2] : undefined;
    out.set(sunset(typeof height === "number" ? height : 0), 16 + index * 3);
  });
  return out;
}

/** A binary WebSocket message, from the server: no mask. */
function message(payload: Buffer): Buffer {
  const size = payload.length;
  const head = size < 126 ? Buffer.from([0x82, size]) : Buffer.from([0x82, 126, size >> 8, size & 0xff]);
  return Buffer.concat([head, payload]);
}

/** `/api/player/ws` sends one frame of the preview and stays open. Any other WebSocket closes. */
export function upgrade(incoming: IncomingMessage, client: Duplex): void {
  const key = incoming.headers["sec-websocket-key"];
  const path = new URL(incoming.url ?? "/", "http://mock").pathname;
  if (path !== "/api/player/ws" || typeof key !== "string") {
    client.destroy();
    return;
  }
  const accept = createHash("sha1").update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
  client.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  client.write(message(frame()));
  client.on("error", () => {
    client.destroy();
  });
}
