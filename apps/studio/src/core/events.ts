import { type Status, isStrings, readStatus } from "./control.ts";
import { type MusicChange, readMusicChange } from "./music.ts";
import { type Player, readPlayer } from "./library.ts";
import { CLIENT } from "./http.ts";
import { type LinkStatus, readStatus as readLink } from "./remote.ts";
import { type Status as AutopilotStatus, readStatus as readAutopilot } from "./autopilot.ts";
import { type Status as DreamviewStatus, readStatus as readDreamview } from "./dreamview.ts";

/** What `POST /api/apply` changed on the lights in `ids`. A key that is missing did not change. */
export interface Applied {
  kind: "applied";
  ids: string[];
  power?: boolean;
  brightness?: number;
  color?: string;
  colorTemp?: number;
  /** One `#RRGGBB` per LED, or `null` when a solid change replaced the drawing. */
  drawing?: string[] | null;
  /** The code of a scene, or `null` when a drawing or a solid change replaced the scene. */
  scene?: string | null;
  /** The color choice of `scene`, or `null` with no scene. */
  hue?: number | null;
  /** The code of a music effect, or `null` when another change replaced it. */
  music?: number | null;
  /** The music effect with its controls, or `null` as `music`. */
  musicChange?: MusicChange | null;
  /** The change painted zones: each light holds its own colors, which its status gives. */
  segment?: true;
}

export interface Changed {
  kind: "changed";
  what: "devices" | "rooms" | "presets" | "basic-scenes" | "pads" | "stages" | "library" | "remote" | "autopilot" | "all";
}

export interface Read {
  kind: "status";
  id: string;
  state: Status;
}

/** A change of state of one player: load, play, pause, stop, seek, output, a fault, the end of the track. `state.device` names the player. */
export interface PlayerEvent {
  kind: "player";
  state: Player;
}

/** A change of state of the link to the relay of remote access. */
export interface RemoteEvent {
  kind: "remote";
  status: LinkStatus;
}

/** A change of state of Autopilot. `stopped` says why `program` stopped. */
export interface AutopilotEvent {
  kind: "autopilot";
  status: AutopilotStatus;
  stopped: "stopped" | "end" | "off" | null;
  /** The program that the change is about, or `null`. */
  program: string | null;
}

/** A change of state of DreamView. */
export interface DreamviewEvent {
  kind: "dreamview";
  status: DreamviewStatus;
}

export type ServerEvent = Applied | Changed | Read | PlayerEvent | RemoteEvent | AutopilotEvent | DreamviewEvent;

const AREAS: readonly string[] = ["devices", "rooms", "presets", "basic-scenes", "pads", "stages", "library", "remote", "autopilot", "all"] satisfies Changed["what"][];
const isArea = (value: unknown): value is Changed["what"] => typeof value === "string" && AREAS.includes(value);

function applied(body: object): Applied | null {
  const field = (key: string): unknown => Reflect.get(body, key);
  const ids = field("ids");
  if (!isStrings(ids)) return null;
  const [power, brightness, color, colorTemp, drawing, scene, hue, music] = [
    "power",
    "brightness",
    "color",
    "color_temp",
    "drawing",
    "scene",
    "hue",
    "music",
  ].map((key) => field(key));
  const event: Applied = { kind: "applied", ids };
  if (typeof power === "boolean") event.power = power;
  if (typeof brightness === "number") event.brightness = brightness;
  if (typeof color === "string") event.color = color;
  if (typeof colorTemp === "number") event.colorTemp = colorTemp;
  if (drawing === null || isStrings(drawing)) event.drawing = drawing;
  if (scene === null || typeof scene === "string") event.scene = scene;
  if (hue === null || typeof hue === "number") event.hue = hue;
  if (music === null || typeof music === "number") event.music = music;
  const musicChange = field("music_change");
  const read = readMusicChange(musicChange);
  if (musicChange === null || read !== null) event.musicChange = read;
  if (field("segment") !== undefined) event.segment = true;
  return event;
}

const STOPS: readonly string[] = ["stopped", "end", "off"] satisfies NonNullable<AutopilotEvent["stopped"]>[];
const isStop = (value: unknown): value is NonNullable<AutopilotEvent["stopped"]> => typeof value === "string" && STOPS.includes(value);

function autopilotEvent(field: (key: string) => unknown): AutopilotEvent | null {
  const status = readAutopilot(field("status"));
  if (status === null) return null;
  const [stopped, program] = [field("stopped"), field("program")];
  return { kind: "autopilot", status, stopped: isStop(stopped) ? stopped : null, program: typeof program === "string" ? program : null };
}

/** `null` for an event of this page, of another version, or that does not parse. */
function parse(data: string): ServerEvent | null {
  let body: unknown;
  try {
    body = JSON.parse(data);
  } catch {
    return null;
  }
  if (typeof body !== "object" || body === null) return null;
  const field = (key: string): unknown => Reflect.get(body, key);
  if (field("v") !== 1 || field("client") === CLIENT) return null;
  if (field("kind") === "applied") return applied(body);
  if (field("kind") === "status") {
    const [id, state] = [field("id"), readStatus(body)];
    return typeof id === "string" && state !== null ? { kind: "status", id, state } : null;
  }
  if (field("kind") === "player") {
    const state = readPlayer(body);
    return state === null ? null : { kind: "player", state };
  }
  if (field("kind") === "remote") {
    const status = readLink(field("status"));
    return status === null ? null : { kind: "remote", status };
  }
  if (field("kind") === "autopilot") return autopilotEvent(field);
  if (field("kind") === "dreamview") {
    // The status comes as the event itself, or under `status`.
    const status = readDreamview(field("status") ?? body);
    return status === null ? null : { kind: "dreamview", status };
  }
  const what = field("what");
  return field("kind") === "changed" && isArea(what) ? { kind: "changed", what } : null;
}

const listeners = new Set<(event: ServerEvent) => void>();
let source: EventSource | null = null;

function open(): void {
  source = new EventSource("/api/events");
  let lost = false;
  source.addEventListener("message", (message: MessageEvent<string>) => {
    const event = parse(message.data);
    if (event) for (const listener of listeners) listener(event);
  });
  source.addEventListener("error", () => {
    lost = true;
  });
  // The link drops the events that the server sends while it is down: read everything again.
  source.addEventListener("open", () => {
    if (!lost) return;
    lost = false;
    for (const listener of listeners) listener({ kind: "changed", what: "all" });
  });
}

export function listen(listener: (event: ServerEvent) => void): () => void {
  listeners.add(listener);
  if (source === null) open();
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) {
      source?.close();
      source = null;
    }
  };
}
