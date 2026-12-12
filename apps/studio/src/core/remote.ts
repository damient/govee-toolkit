// `/api/remote`: the link to the relay, and the actions that a web page outside the LAN can run.

import { Failure, request, send } from "./http.ts";

export type Run =
  | { kind: "basic_scene"; scene: string }
  | { kind: "stage_scene"; track?: string; scene: string }
  | { kind: "track"; track: string; repeat: boolean; room?: string }
  | { kind: "stop"; room?: string }
  | { kind: "pause"; room?: string }
  | { kind: "power"; on: boolean; room?: string }
  | { kind: "brightness"; level: number; room?: string };

export interface RemoteAction {
  /** A UUID that the server gives. A web page sends it to run the action. */
  id: string;
  run: Run;
  /** A timed action refuses a run while the last one plays. */
  single: boolean;
  /** Minutes from the start of a run to the next run. */
  pause: number;
}

export type LinkState = "off" | "connecting" | "online" | "offline" | "refused" | "replaced" | "rejected";

export interface LinkStatus {
  state: LinkState;
  /** The raw message of `offline` and `rejected`. */
  error: string | null;
}

export interface Remote {
  enabled: boolean;
  studioId: string | null;
  keySaved: boolean;
  /** The last characters of the saved key. */
  keyEnd: string | null;
  status: LinkStatus;
  actions: RemoteAction[];
  /** The relay accepted this studio ID and key once. */
  verified: boolean;
  /** One timed action at a time across all the actions. */
  single: boolean;
  /** Minutes from the start of any run to the next start. */
  pause: number;
}

export const PAUSE_MAX = 1440;

type Body = Record<string, unknown>;
const isObject = (value: unknown): value is Body => typeof value === "object" && value !== null && !Array.isArray(value);
const text = (body: Body, key: string): string | null => (typeof body[key] === "string" ? body[key] : null);

const STATES: readonly string[] = ["off", "connecting", "online", "offline", "refused", "replaced", "rejected"] satisfies LinkState[];
const isState = (value: unknown): value is LinkState => typeof value === "string" && STATES.includes(value);

export function readStatus(value: unknown): LinkStatus | null {
  if (!isObject(value)) return null;
  const state = value["state"];
  return isState(state) ? { state, error: text(value, "error") } : null;
}

const hasRoom = (value: Record<string, unknown>): boolean => value["room"] === undefined || typeof value["room"] === "string";

function isRun(value: unknown): value is Run {
  if (!isObject(value)) return false;
  switch (value["kind"]) {
    case "basic_scene":
      return typeof value["scene"] === "string";
    case "stage_scene":
      return typeof value["scene"] === "string" && (value["track"] === undefined || typeof value["track"] === "string");
    case "track":
      return typeof value["track"] === "string" && hasRoom(value);
    case "stop":
    case "pause":
      return hasRoom(value);
    case "power":
      return typeof value["on"] === "boolean" && hasRoom(value);
    case "brightness":
      return typeof value["level"] === "number" && hasRoom(value);
    default:
      return false;
  }
}

function readAction(value: unknown): RemoteAction | null {
  if (!isObject(value) || typeof value["id"] !== "string" || !isRun(value["run"])) return null;
  const pause = typeof value["pause"] === "number" ? value["pause"] : 0;
  return { id: value["id"], run: value["run"], single: value["single"] !== false, pause };
}

function readRemote(body: unknown): Remote {
  const status = isObject(body) ? readStatus(body["status"]) : null;
  if (!isObject(body) || status === null) throw new Failure("unreadable");
  const list = Array.isArray(body["actions"]) ? body["actions"] : [];
  return {
    enabled: body["enabled"] === true,
    studioId: text(body, "studio_id"),
    keySaved: body["key_saved"] === true,
    keyEnd: text(body, "key_end"),
    status,
    actions: list.map((item) => readAction(item)).filter((item) => item !== null),
    verified: body["verified"] === true,
    single: body["single"] !== false,
    pause: typeof body["pause"] === "number" ? body["pause"] : 0,
  };
}

export async function remote(): Promise<Remote> {
  return readRemote(await request("/api/remote"));
}

/** An absent field keeps its value, and `null` clears it. */
export interface LinkChange {
  enabled?: boolean;
  single?: boolean;
  pause?: number;
  studio_id?: string | null;
  key?: string | null;
}

export async function saveLink(change: LinkChange): Promise<Remote> {
  return readRemote(await send("/api/remote", "PUT", JSON.stringify(change)));
}

export type NewAction = Omit<RemoteAction, "id">;

export async function addAction(action: NewAction): Promise<Remote> {
  return readRemote(await send("/api/remote/actions", "POST", JSON.stringify(action)));
}

const path = (id: string): string => `/api/remote/actions/${encodeURIComponent(id)}`;

export async function updateAction(id: string, action: NewAction): Promise<Remote> {
  return readRemote(await send(path(id), "PUT", JSON.stringify(action)));
}

/** A page that holds the old ID runs nothing. */
export async function deleteAction(id: string): Promise<Remote> {
  return readRemote(await send(path(id), "DELETE", ""));
}
