import { setTimeout as sleep } from "node:timers/promises";

import { candidates } from "./address.ts";
import { APPLIER, type Link, Refused, type Server, call, find, openEvents } from "./client.ts";
import { events } from "./events.ts";
import { type Json, objects, text } from "./json.ts";
import {
  type Dreamview,
  type Light,
  type Player,
  type Program,
  type Room,
  type Scene,
  readBasicScenes,
  readDreamview,
  readLight,
  readPlayer,
  readPrograms,
  readRooms,
  readStageScenes,
} from "./model.ts";

const RETRY_MS = 1000;
/** A proxy can hold the head of the event stream until its first event, 15 s later. */
const STREAM_MS = 500;
/** A stream that ends sooner waits for the next retry. */
const HELD_MS = 1000;
/** How long a press waits for Studio, for example across a restart of the server. */
const PRESS_MS = 5000;

export interface Access {
  /** The address that the user typed. Empty for Studio on this computer. */
  address: string;
  /** The access cookie of that address. */
  cookie: string;
}

/** One link to Studio, and what it last said. */
export class Studio {
  /** Runs when a key must draw itself again. */
  changed: () => void = () => {};
  link: Link = "offline";
  /** The server that answers, or the last one that did. */
  server: Server | null = null;
  players: Player[] = [];
  scenes: Scene[] = [];
  /** The ID of the active basic scene. */
  active: string | null = null;
  rooms: Room[] = [];
  programs: Program[] = [];
  dreamview: Dreamview = { state: "off", mode: "screen", fault: null };
  readonly lights = new Map<string, Light>();
  readonly #log: (message: string) => void;
  readonly #retry: number;
  #access: Access = { address: "", cookie: "" };
  #round = new AbortController();
  #closed = false;
  /** Everything but the lights, after a connection: an absent light takes a scan. */
  #first: Promise<unknown> = Promise.resolve();
  readonly #waiting = new Set<() => void>();

  constructor(log: (message: string) => void, retry = RETRY_MS) {
    this.#log = log;
    this.#retry = retry;
  }

  /** Drops the link and opens it again, to this address. */
  use(access: Access): void {
    this.#access = access;
    this.#round.abort();
  }

  close(): void {
    this.#closed = true;
    this.#round.abort();
  }

  /** Keeps the link open until `close`. */
  async run(): Promise<void> {
    while (!this.#closed) {
      this.#round = new AbortController();
      const { signal } = this.#round;
      // One link at a time.
      // oxlint-disable-next-line no-await-in-loop
      const held = await this.#connect(signal).catch((error: unknown) => {
        if (!signal.aborted && this.link === "online") this.#log(`link: ${String(error)}`);
        return false;
      });
      if (signal.aborted) {
        this.lights.clear();
        this.#set("offline");
      }
      // The stream ended: the server restarts, or it is there and answers at once.
      if (held) continue;
      if (this.link === "online") this.#set("offline");
      // `use` ends the wait.
      // oxlint-disable-next-line no-await-in-loop
      await sleep(this.#retry, null, { signal }).catch(() => null);
    }
  }

  /** Settles when Studio can take a command, or after `limit` at most. */
  async ready(limit = PRESS_MS): Promise<void> {
    if (this.link === "code") return;
    const online = async (): Promise<void> => {
      if (this.link !== "online") {
        await new Promise<void>((resolve) => {
          this.#waiting.add(resolve);
        });
      }
      await this.#first;
    };
    const timer = new AbortController();
    await Promise.race([online(), sleep(limit, null, { signal: timer.signal }).catch(() => null)]);
    timer.abort();
  }

  /** Throws when no server answered yet. */
  request(method: string, path: string, body?: Json): Promise<Json> {
    if (this.server === null || this.link !== "online") return Promise.reject(new Error("Studio does not answer"));
    return call(this.server, method, path, body);
  }

  async readPlayers(): Promise<Player[]> {
    const body = await this.request("GET", "/players");
    this.players = objects(body["players"]).map((player) => readPlayer(player));
    this.changed();
    return this.players;
  }

  /** `reachable` keeps the lights that the server heard from: another one costs a scan. */
  async #lightIds(reachable: boolean): Promise<string[]> {
    const body = await this.request("GET", "/devices");
    return objects(body["devices"])
      .filter((device) => !reachable || device["reachable"] === true)
      .flatMap((device) => text(device["id"]) ?? []);
  }

  async readLight(id: string): Promise<Light> {
    const light = readLight(id, await this.request("GET", `/devices/${encodeURIComponent(id)}/status`));
    this.lights.set(id, light);
    this.changed();
    return light;
  }

  /** A light that does not answer keeps no state. */
  async readLights(reachable: boolean): Promise<void> {
    const ids = await this.#lightIds(reachable);
    if (!reachable) for (const id of this.lights.keys()) if (!ids.includes(id)) this.lights.delete(id);
    await Promise.all(
      ids.map((id) =>
        this.readLight(id).catch(() => {
          this.lights.delete(id);
        }),
      ),
    );
  }

  #set(link: Link): void {
    if (link === this.link) return;
    this.link = link;
    this.#log(link === "online" ? `online: ${this.server?.origin ?? ""}` : link);
    if (link !== "offline") {
      for (const resolve of this.#waiting) resolve();
      this.#waiting.clear();
    }
    this.changed();
  }

  /** Answers whether the link was up: the caller then connects again at once. */
  async #connect(signal: AbortSignal): Promise<boolean> {
    const { address, cookie } = this.#access;
    const { server, link } = await find(candidates(address), cookie);
    if (signal.aborted) return false;
    this.server = server ?? this.server;
    if (link !== "online" || this.server === null) {
      this.#set(link);
      return false;
    }
    // Before the first read, so that no change falls between the two.
    const opening = openEvents(this.server, signal);
    const quick = await Promise.race([opening.then(() => true), sleep(STREAM_MS, false)]);
    this.#set("online");
    this.#first = this.#load("all");
    const stream = await opening;
    if (!quick) this.#first = this.#load("all");
    const start = performance.now();
    try {
      for await (const event of events(stream)) this.#take(event);
    } catch (error) {
      if (signal.aborted) return false;
      this.#log(`link: ${String(error)}`);
    }
    return performance.now() - start > HELD_MS;
  }

  #take(event: Json): void {
    const kind = event["kind"];
    if (kind === "player") this.#player(readPlayer(event));
    else if (kind === "applied") this.#applied(event);
    else if (kind === "dreamview") this.setDreamview(readDreamview(event));
    else if (kind === "autopilot") void this.#load("autopilot");
    else if (kind === "changed") void this.#load(text(event["what"]) ?? "all");
    else if (kind === "status" && text(event["id"]) !== null) {
      const id = text(event["id"]) ?? "";
      this.lights.set(id, readLight(id, event));
    } else return;
    this.changed();
  }

  #player(player: Player): void {
    const others = this.players.filter((item) => item.device !== player.device);
    this.players = player.device === null ? [player, ...others] : [...others, player];
  }

  /** DreamView turns the lights on, and puts them back at its stop. */
  setDreamview(next: Dreamview): void {
    const moved = next.state !== this.dreamview.state && next.state !== "starting";
    this.dreamview = next;
    if (moved) void this.#load("devices");
    this.changed();
  }

  #applied(event: Json): void {
    // The keys show it already, and a later press can have changed it since.
    if (event["client"] === APPLIER) return;
    const { ids, power, brightness } = event;
    for (const id of Array.isArray(ids) ? ids : []) {
      const light = this.lights.get(String(id));
      if (light !== undefined) {
        if (typeof power === "boolean") light.on = power;
        if (typeof brightness === "number") light.brightness = brightness;
      }
    }
  }

  /** Settles when all but the lights is read. Never rejects. */
  async #load(what: string): Promise<void> {
    const all = what === "all";
    const parts: Promise<unknown>[] = [];
    const read = (part: Promise<unknown>): void => {
      parts.push(
        part.catch((error: unknown) => {
          this.#log(`read ${what}: ${String(error)}`);
        }),
      );
    };
    if (all) read(this.readPlayers());
    if (all || what === "basic-scenes" || what === "library") read(this.#readScenes());
    if (all || what === "rooms") read(this.#readRooms());
    if (all || what === "autopilot") read(this.readPrograms());
    if (all) read(this.#readDreamview());
    const rest = [...parts];
    if (all || what === "devices") read(this.readLights(false));
    await Promise.all(rest);
  }

  async readPrograms(): Promise<Program[]> {
    this.programs = readPrograms(await this.request("GET", "/autopilot"));
    this.changed();
    return this.programs;
  }

  async #readRooms(): Promise<void> {
    this.rooms = readRooms(await this.request("GET", "/rooms"));
    this.changed();
  }

  async #readDreamview(): Promise<void> {
    this.setDreamview(readDreamview(await this.request("GET", "/dreamview")));
  }

  async #readScenes(): Promise<void> {
    const [basic, library] = await Promise.all([
      this.request("GET", "/basic-scenes"),
      this.request("GET", "/library").catch((error: unknown) => {
        // A server that keeps no files has no library.
        if (error instanceof Refused && error.status === 404) return {};
        throw error;
      }),
    ]);
    this.active = text(basic["active"]);
    this.scenes = [...readBasicScenes(basic), ...readStageScenes(library)];
    this.changed();
  }
}
