// `/api/autopilot`: the programs that show a room on their own, and the programs that run. One program runs per room.

import { Failure, request, send } from "./http.ts";

/** A basic scene, or a Stage scene of a track or of no track. */
export type ProgramScene = { kind: "basic"; scene: string } | { kind: "stage"; track?: string; scene: string };

export interface RandomScene {
  scene: ProgramScene;
  /** The gap from the end of one play to the next, in seconds. */
  min_s: number;
  max_s: number;
  /** A basic scene only. A Stage scene plays for its own length. */
  duration_s?: number;
  weight: number;
}

export interface TimedScene {
  scene: ProgramScene;
  /** Seconds from the start of the program. */
  at_s: number;
  duration_s?: number;
}

export type Day = "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun";

export const DAYS: readonly Day[] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

export interface Schedule {
  days: Day[];
  /** `HH:MM`, local time. */
  start: string;
  /** `HH:MM`. An end before the start is on the next day. Missing: the program runs until a stop. */
  end?: string;
}

export interface Program {
  id: string;
  name: string;
  room: string;
  /** The basic scene that shows when no other scene plays. */
  base: string;
  transition_ms: number;
  random: RandomScene[];
  timed: TimedScene[];
  schedules: Schedule[];
}

export type NewProgram = Omit<Program, "id">;

export interface Active {
  program: string;
  /** Seconds since 1970. */
  started: number;
  until: number | null;
}

export type State = "off" | "idle" | "running";

/** A part of a light that a change by a user holds. */
export type Part = "power" | "brightness" | "look";

/** One change by a user while a program runs, and what it still holds. */
export interface Takeover {
  id: string;
  /** `remote`, or the client of the change. */
  client: string | null;
  /** `basic:<id>`, `remote:<id>`, `stage:<scene>` or `track:<id>`. */
  origin: string | null;
  /** `power`, `brightness`, `color`, `color_temp`, `look` (the kind of look) and `player` (a route of the player). */
  change: Record<string, unknown>;
  /** By light ID. */
  lights: Record<string, Part[]>;
  /** `show`: a show of the user, which ends with the show. `hold`: a stop or a pause of the show of the program. */
  player: "show" | "hold" | null;
  /** Seconds since 1970. */
  since: number;
}

/** One program that runs in its room. */
export interface Running {
  room: string;
  program: string;
  /** What shows now. `null` is the base scene. */
  scene: ProgramScene | null;
  /** Seconds since 1970. */
  ends: number | null;
  forced: boolean;
  /** The lights that did not take the last change. */
  waiting: string[];
  /** The oldest first. */
  takeovers: Takeover[];
  /** The program holds the player of its room. */
  player: boolean;
  /** The lights of the room that a program started later holds. */
  lent: string[];
  /** The room level: the percent of each brightness of the program. */
  level: number;
}

export interface Status {
  state: State;
  /** The oldest start first. */
  running: Running[];
}

export interface Autopilot {
  enabled: boolean;
  programs: Program[];
  active: Active[];
  status: Status;
}

export const runningOf = (status: Status, program: string | null): Running | undefined => status.running.find((item) => item.program === program);

/** The longest transition, in milliseconds. The server refuses more. */
export const TRANSITION_MAX = 3000;

type Body = Record<string, unknown>;
const isObject = (value: unknown): value is Body => typeof value === "object" && value !== null && !Array.isArray(value);
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

export function readScene(value: unknown): ProgramScene | null {
  if (!isObject(value) || typeof value["scene"] !== "string") return null;
  if (value["kind"] === "basic") return { kind: "basic", scene: value["scene"] };
  if (value["kind"] !== "stage") return null;
  return typeof value["track"] === "string" ? { kind: "stage", track: value["track"], scene: value["scene"] } : { kind: "stage", scene: value["scene"] };
}

/** Compares the fields: a scene of the server and a scene of the page can list their keys in another order. */
export function sameScene(a: ProgramScene | null, b: ProgramScene | null): boolean {
  if (a === null || b === null) return a === b;
  const track = (scene: ProgramScene): string | null => (scene.kind === "stage" ? (scene.track ?? null) : null);
  return a.kind === b.kind && a.scene === b.scene && track(a) === track(b);
}

/** The server checked each program: the shape is the one that it writes. */
function readProgram(value: unknown): Program | null {
  if (!isObject(value) || typeof value["id"] !== "string" || typeof value["name"] !== "string") return null;
  return {
    id: value["id"],
    name: value["name"],
    room: String(value["room"]),
    base: String(value["base"]),
    transition_ms: typeof value["transition_ms"] === "number" ? value["transition_ms"] : 0,
    random: list(value["random"]).filter((item): item is RandomScene => isObject(item) && readScene(item["scene"]) !== null),
    timed: list(value["timed"]).filter((item): item is TimedScene => isObject(item) && readScene(item["scene"]) !== null),
    schedules: list(value["schedules"]).filter((item): item is Schedule => isObject(item) && Array.isArray(item["days"])),
  };
}

const STATES: readonly string[] = ["off", "idle", "running"] satisfies State[];

const HOLDS: readonly (Takeover["player"] & string)[] = ["show", "hold"];

function readTakeover(value: unknown): Takeover | null {
  if (!isObject(value) || typeof value["id"] !== "string" || !isObject(value["lights"])) return null;
  const lights: Record<string, Part[]> = {};
  for (const [id, parts] of Object.entries(value["lights"])) lights[id] = list(parts).filter((part): part is Part => part === "power" || part === "brightness" || part === "look");
  const player = HOLDS.find((hold) => hold === value["player"]) ?? null;
  return {
    id: value["id"],
    client: typeof value["client"] === "string" ? value["client"] : null,
    origin: typeof value["origin"] === "string" ? value["origin"] : null,
    change: isObject(value["change"]) ? value["change"] : {},
    lights,
    player,
    since: typeof value["since"] === "number" ? value["since"] : 0,
  };
}

const isState = (value: unknown): value is State => typeof value === "string" && STATES.includes(value);

const strings = (value: unknown): string[] => list(value).filter((item) => typeof item === "string");

function readRunning(value: unknown): Running | null {
  if (!isObject(value) || typeof value["program"] !== "string" || typeof value["room"] !== "string") return null;
  return {
    room: value["room"],
    program: value["program"],
    scene: readScene(value["scene"]),
    ends: typeof value["ends"] === "number" ? value["ends"] : null,
    forced: value["forced"] === true,
    waiting: strings(value["waiting"]),
    takeovers: list(value["takeovers"])
      .map((item) => readTakeover(item))
      .filter((item) => item !== null),
    player: value["player"] !== false,
    lent: strings(value["lent"]),
    level: typeof value["level"] === "number" ? value["level"] : 100,
  };
}

export function readStatus(value: unknown): Status | null {
  if (!isObject(value)) return null;
  const state = value["state"];
  if (!isState(state)) return null;
  const running = list(value["running"])
    .map((item) => readRunning(item))
    .filter((item) => item !== null);
  return { state, running };
}

/** No program: the status of a server that Studio does not reach. */
export const IDLE: Status = { state: "idle", running: [] };

function readActive(value: unknown): Active | null {
  if (!isObject(value) || typeof value["program"] !== "string" || typeof value["started"] !== "number") return null;
  return { program: value["program"], started: value["started"], until: typeof value["until"] === "number" ? value["until"] : null };
}

function readAutopilot(body: unknown): Autopilot {
  const status = isObject(body) ? readStatus(body["status"]) : null;
  if (!isObject(body) || status === null) throw new Failure("unreadable");
  return {
    enabled: body["enabled"] === true,
    programs: list(body["programs"])
      .map((item) => readProgram(item))
      .filter((item) => item !== null),
    active: list(body["active"])
      .map((item) => readActive(item))
      .filter((item) => item !== null),
    status,
  };
}

export async function autopilot(): Promise<Autopilot> {
  return readAutopilot(await request("/api/autopilot"));
}

export async function setEnabled(enabled: boolean): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot", "PUT", JSON.stringify({ enabled })));
}

export async function startProgram(program: string): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot/start", "POST", JSON.stringify({ program })));
}

/** Stops `program`. `null` stops every program. */
export async function stopProgram(program: string | null): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot/stop", "POST", program === null ? "" : JSON.stringify({ program })));
}

/** Gives what a change by a user holds back to `program`. `id` `null`: everything that users hold in its room. */
export async function giveBack(program: string, id: string | null): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot/release", "POST", JSON.stringify(id === null ? { program } : { program, id })));
}

/** The room level of `program`, 1 to 100: the percent of each brightness of the program. */
export async function setLevel(program: string, level: number): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot/level", "PUT", JSON.stringify({ program, level })));
}

/** A program plays a Stage scene: a basic scene goes on its lights and leaves the show on the others. */
export async function programShows(): Promise<boolean> {
  const status = await autopilot().then(
    (state) => state.status,
    () => IDLE,
  );
  return status.running.some((item) => item.player && item.scene?.kind === "stage");
}

/**
 * Shows a scene of `program`, which runs, and keeps the program. `null` is the base scene. `duration_s` is the length
 * of a scene that the saved program does not play. A Stage scene plays for its own.
 */
export async function forceScene(program: string, scene: ProgramScene | null, duration_s?: number): Promise<Autopilot> {
  const body = duration_s === undefined ? { program, scene } : { program, scene, duration_s };
  return readAutopilot(await send("/api/autopilot/play", "POST", JSON.stringify(body)));
}

const path = (id: string): string => `/api/autopilot/programs/${encodeURIComponent(id)}`;

/** The answer of an edit holds the programs alone: read the page again after it. */
export async function addProgram(program: NewProgram): Promise<void> {
  await send("/api/autopilot/programs", "POST", JSON.stringify(program));
}

export async function updateProgram(id: string, program: NewProgram): Promise<void> {
  await send(path(id), "PUT", JSON.stringify(program));
}

export async function deleteProgram(id: string): Promise<void> {
  await send(path(id), "DELETE", "");
}
