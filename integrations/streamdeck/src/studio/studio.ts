import { setTimeout as sleep } from "node:timers/promises";

import { candidates } from "./address.ts";
import { APPLIER, Refused, type Server, call, openEvents, probe } from "./client.ts";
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

const RETRY_MS = 5000;

export type Link = "offline" | "code" | "online";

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
      await this.#connect(signal).catch((error: unknown) => {
        if (!signal.aborted) this.#log(`link: ${String(error)}`);
      });
      if (this.link === "online") this.#set("offline");
      // `use` ends the wait.
      // oxlint-disable-next-line no-await-in-loop
      await sleep(this.#retry, null, { signal }).catch(() => null);
    }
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
    this.changed();
  }

  async #find(): Promise<Link> {
    const { address, cookie } = this.#access;
    for (const origin of candidates(address)) {
      const server = { origin, cookie };
      // The first server of the order wins.
      // oxlint-disable-next-line no-await-in-loop
      const answer = await probe(server);
      if (answer !== "none") {
        this.server = server;
        return answer === "open" ? "online" : "code";
      }
    }
    return "offline";
  }

  async #connect(signal: AbortSignal): Promise<void> {
    const link = await this.#find();
    if (signal.aborted) return;
    if (link !== "online" || this.server === null) {
      this.#set(link);
      return;
    }
    // Before the first read, so that no change falls between the two.
    const stream = await openEvents(this.server, signal);
    this.lights.clear();
    this.#set("online");
    this.#load("all");
    for await (const event of events(stream)) this.#take(event);
  }

  #take(event: Json): void {
    const kind = event["kind"];
    if (kind === "player") this.#player(readPlayer(event));
    else if (kind === "applied") this.#applied(event);
    else if (kind === "dreamview") this.setDreamview(readDreamview(event));
    else if (kind === "autopilot") this.#load("autopilot");
    else if (kind === "changed") this.#load(text(event["what"]) ?? "all");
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
    if (moved) this.#load("devices");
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

  #load(what: string): void {
    const all = what === "all";
    const read = (part: Promise<unknown>): void => {
      part.catch((error: unknown) => {
        this.#log(`read ${what}: ${String(error)}`);
      });
    };
    if (all) read(this.readPlayers());
    if (all || what === "basic-scenes" || what === "library") read(this.#readScenes());
    if (all || what === "devices") read(this.readLights(false));
    if (all || what === "rooms") read(this.#readRooms());
    if (all || what === "autopilot") read(this.readPrograms());
    if (all) read(this.#readDreamview());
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
