// `/api/autopilot`: `docs/autopilot.md` gives the fields. One program runs per room.

import { Failure, request, send } from "./http.ts";
import { isObject, list, strings } from "./read.ts";

export type ProgramScene = { kind: "basic"; scene: string } | { kind: "stage"; track?: string; scene: string };

export interface RandomScene {
  scene: ProgramScene;
  min_s: number;
  max_s: number;
  /** A basic scene only. A Stage scene plays for its own length. */
  duration_s?: number;
  weight: number;
}

export interface TimedScene {
  scene: ProgramScene;
  at_s: number;
  duration_s?: number;
}

export type Day = "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun";

export const DAYS: readonly Day[] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

export interface Schedule {
  days: Day[];
  start: string;
  end?: string;
}

export interface Program {
  id: string;
  name: string;
  room: string;
  base: string;
  transition_ms: number;
  random: RandomScene[];
  timed: TimedScene[];
  schedules: Schedule[];
}

export type NewProgram = Omit<Program, "id">;

export type State = "off" | "idle" | "running";

export type Part = "power" | "brightness" | "look";

export interface Takeover {
  id: string;
  client: string | null;
  origin: string | null;
  change: Record<string, unknown>;
  lights: Record<string, Part[]>;
  /** `show`: a show of the user, which ends with the show. `hold`: a stop or a pause of the show of the program. */
  player: "show" | "hold" | null;
  /** Seconds since 1970. */
  since: number;
}

export interface Running {
  room: string;
  program: string;
  /** `null` is the base scene. */
  scene: ProgramScene | null;
  /** Seconds since 1970. */
  ends: number | null;
  waiting: string[];
  /** The oldest first. */
  takeovers: Takeover[];
  player: boolean;
  playerHolder: string | null;
  lent: string[];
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
  status: Status;
}

export const runningOf = (status: Status, program: string | null): Running | undefined => status.running.find((item) => item.program === program);


export function readScene(value: unknown): ProgramScene | null {
  if (!isObject(value) || typeof value["scene"] !== "string") return null;
  if (value["kind"] === "basic") return { kind: "basic", scene: value["scene"] };
  if (value["kind"] !== "stage") return null;
  return typeof value["track"] === "string" ? { kind: "stage", track: value["track"], scene: value["scene"] } : { kind: "stage", scene: value["scene"] };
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


function readRunning(value: unknown): Running | null {
  if (!isObject(value) || typeof value["program"] !== "string" || typeof value["room"] !== "string") return null;
  return {
    room: value["room"],
    program: value["program"],
    scene: readScene(value["scene"]),
    ends: typeof value["ends"] === "number" ? value["ends"] : null,
    waiting: strings(value["waiting"]),
    takeovers: list(value["takeovers"])
      .map((item) => readTakeover(item))
      .filter((item) => item !== null),
    player: value["player"] !== false,
    playerHolder: typeof value["player_holder"] === "string" ? value["player_holder"] : null,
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

function readAutopilot(body: unknown): Autopilot {
  const status = isObject(body) ? readStatus(body["status"]) : null;
  if (!isObject(body) || status === null) throw new Failure("unreadable");
  return {
    enabled: body["enabled"] === true,
    programs: list(body["programs"])
      .map((item) => readProgram(item))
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

export async function stopProgram(program: string | null): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot/stop", "POST", program === null ? "" : JSON.stringify({ program })));
}

/** Gives what a change by a user holds back to `program`. `id` `null`: everything that users hold in its room. */
export async function giveBack(program: string, id: string | null): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot/release", "POST", JSON.stringify(id === null ? { program } : { program, id })));
}

export async function setLevel(program: string, level: number): Promise<Autopilot> {
  return readAutopilot(await send("/api/autopilot/level", "PUT", JSON.stringify({ program, level })));
}

/** `null` is the base scene. `duration_s` applies only to a basic scene that the saved program does not play. */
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
