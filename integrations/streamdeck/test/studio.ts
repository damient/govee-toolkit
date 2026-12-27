import { once } from "node:events";
import { type IncomingMessage, type ServerResponse, createServer } from "node:http";
import type { AddressInfo } from "node:net";

export interface Call {
  method: string;
  path: string;
  body: unknown;
}

interface FakePlayer {
  state: string;
  track: string | null;
  scene: string | null;
  device: string | null;
}

async function bodyOf(request: IncomingMessage): Promise<Record<string, unknown>> {
  const chunks: Buffer[] = [];
  for await (const chunk of request) chunks.push(Buffer.from(chunk as Uint8Array));
  return chunks.length === 0 ? {} : (JSON.parse(Buffer.concat(chunks).toString()) as Record<string, unknown>);
}

const send = (response: ServerResponse, status: number, body: unknown): void => {
  response.writeHead(status, { "Content-Type": "application/json" }).end(JSON.stringify(body));
};

export class FakeStudio {
  calls: Call[] = [];
  code: string | null = null;
  refuse: string | null = null;
  /** The lights that fail a change. `offline`: the light does not answer. */
  failing: Record<string, { offline: boolean }> = {};
  active: string | null = null;
  dreamview = { state: "off", mode: "screen", fault: null as { code: string } | null };
  running: string[] = [];
  lights: Record<string, { on: boolean; brightness: number }> = {
    A: { on: true, brightness: 40 },
    B: { on: false, brightness: 80 },
  };
  players: FakePlayer[] = [{ state: "empty", track: null, scene: null, device: null }];
  readonly #streams = new Set<ServerResponse>();
  readonly #server = createServer((request, response) => {
    this.#answer(request, response).catch((error: unknown) => {
      send(response, 500, { error: String(error) });
    });
  });

  async start(port = 0): Promise<string> {
    this.#server.listen(port, "127.0.0.1");
    await once(this.#server, "listening");
    return `http://127.0.0.1:${String((this.#server.address() as AddressInfo).port)}`;
  }

  stop(): void {
    this.#server.close();
    this.#server.closeAllConnections();
  }

  publish(event: object): void {
    for (const stream of this.#streams) stream.write(`data: ${JSON.stringify({ v: 1, client: null, ...event })}\n\n`);
  }

  #granted(request: IncomingMessage): boolean {
    return this.code === null || request.headers.cookie === `studio_access=token-${this.code}`;
  }

  async #answer(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const { method = "GET" } = request;
    const url = new URL(request.url ?? "/", "http://studio");
    const path = url.pathname.slice(4);
    const body = await bodyOf(request);
    if (path === "/access/login") {
      if (body["code"] !== this.code) {
        send(response, 401, { error: "wrong", code: "access_wrong" });
        return;
      }
      response.setHeader("Set-Cookie", `studio_access=token-${String(this.code)}; Path=/; HttpOnly`);
      send(response, 200, { set: true, granted: true });
      return;
    }
    if (path === "/access") {
      send(response, 200, { set: this.code !== null, granted: this.#granted(request) });
      return;
    }
    if (!this.#granted(request)) {
      send(response, 401, { error: "code", code: "access_code" });
      return;
    }
    if (method === "GET") {
      this.#read(path, response);
      return;
    }
    this.calls.push({ method, path: path + url.search, body });
    if (this.refuse !== null) {
      send(response, 409, { error: this.refuse, code: this.refuse });
      return;
    }
    this.#write(path, { ...body, client: request.headers["x-studio-client"] ?? null }, response);
  }

  #autopilot(): object {
    return {
      programs: [{ id: "p1", name: "Party" }, { id: "p2", name: "Night" }],
      status: { state: "idle", running: this.running.map((program) => ({ program })) },
    };
  }

  #read(path: string, response: ServerResponse): void {
    if (path === "/events") {
      response.writeHead(200, { "Content-Type": "text/event-stream" }).write(":\n\n");
      this.#streams.add(response);
      return;
    }
    const id = /^\/devices\/([^/]+)\/status$/u.exec(path)?.[1] ?? "";
    const light = this.lights[id];
    if (light !== undefined) {
      send(response, 200, { online: true, id, ...light, brightness_range: [1, 100], features: { color: id === "A", color_temp: id === "A" ? [2700, 6500] : [2000, 4000] } });
      return;
    }
    const answers: Record<string, unknown> = {
      "/devices": { devices: Object.keys(this.lights).map((key) => ({ id: key })) },
      "/rooms": { rooms: [{ id: "room-1", name: "Den", devices: ["B"] }] },
      "/dreamview": this.dreamview,
      "/autopilot": this.#autopilot(),
      "/players": { players: this.players },
      "/basic-scenes": { active: this.active, scenes: [{ id: "scene-1", name: "Evening" }] },
      "/library": {
        folder: "/work",
        tracks: [{ id: "rain", title: "Rain", scenes: [{ id: "storm", name: "Storm", error: null }], error: null }],
        scenes: [{ id: "storm", name: "Calm storm", error: null }, { id: "bad", name: null, error: "does not read" }],
      },
    };
    const answer = answers[path];
    send(response, answer === undefined ? 404 : 200, answer ?? { error: "not found" });
  }

  #write(path: string, body: Record<string, unknown>, response: ServerResponse): void {
    const [player] = this.players;
    if (path === "/apply") {
      const ids = body["ids"] as string[];
      for (const id of ids.filter((item) => this.failing[item] === undefined)) {
        const light = this.lights[id];
        if (light !== undefined && typeof body["power"] === "boolean") light.on = body["power"];
        if (light !== undefined && typeof body["brightness"] === "number") light.brightness = body["brightness"];
      }
      this.publish({ kind: "applied", ...body });
      send(response, 200, { devices: ids.map((id) => ({ id, ok: this.failing[id] === undefined, error: this.failing[id] ?? null })) });
      return;
    }
    if (path.startsWith("/dreamview/")) {
      const start = path.endsWith("start");
      const failed = start && body["mode"] === "music";
      this.dreamview = { state: start ? (failed ? "failed" : "on") : "off", mode: start ? (failed ? "music" : "screen") : this.dreamview.mode, fault: failed ? { code: "permission" } : null };
      send(response, 200, this.dreamview);
      return;
    }
    if (path.startsWith("/autopilot/")) {
      this.running = path.endsWith("start") ? [String(body["program"])] : [];
      send(response, 200, this.#autopilot());
      return;
    }
    if (path.startsWith("/basic-scenes/") && path.endsWith("/play")) {
      this.active = path.split("/")[2] ?? null;
      this.publish({ kind: "changed", what: "basic-scenes" });
      send(response, 200, { devices: [] });
      return;
    }
    if (path === "/player/press" && player !== undefined) {
      const held = player.scene === body["scene"] && player.state === "playing";
      Object.assign(player, { state: held ? "paused" : "playing", track: body["track"], scene: body["scene"] });
    } else if (path.startsWith("/player/") && player !== undefined) {
      player.state = { play: "playing", pause: "paused", stop: "stopped" }[path.slice(8)] ?? player.state;
    }
    this.publish({ kind: "player", ...player });
    send(response, 200, { ...player, devices: [] });
  }
}

export async function until(ready: () => boolean, what: string): Promise<void> {
  const end = Date.now() + 5000;
  while (!ready()) {
    if (Date.now() > end) throw new Error(`no ${what} in 5 s`);
    // oxlint-disable-next-line no-await-in-loop
    await new Promise((resolve) => {
      setTimeout(resolve, 10);
    });
  }
}
