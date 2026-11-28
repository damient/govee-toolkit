import { type Status, readStatus } from "./control.ts";
import { CLIENT } from "./http.ts";

/** What `POST /api/apply` changed on the lights in `ids`. A key that is missing did not change. */
export interface Applied {
  kind: "applied";
  ids: string[];
  power?: boolean;
  brightness?: number;
  /** `#RRGGBB`. */
  color?: string;
  /** In kelvin. */
  colorTemp?: number;
  /** One `#RRGGBB` per LED, or `null` when a solid change replaced the drawing. */
  drawing?: string[] | null;
}

/** A write that changed the data of `what`. `all` asks for a full read. */
export interface Changed {
  kind: "changed";
  what: "devices" | "rooms" | "presets" | "all";
}

/** What a light answered to a read that another page shared. */
export interface Read {
  kind: "status";
  id: string;
  state: Status;
}

export type ServerEvent = Applied | Changed | Read;

const AREAS: readonly string[] = ["devices", "rooms", "presets", "all"] satisfies Changed["what"][];
const isArea = (value: unknown): value is Changed["what"] => typeof value === "string" && AREAS.includes(value);
const isColors = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((item) => typeof item === "string");

function applied(body: object): Applied | null {
  const field = (key: string): unknown => Reflect.get(body, key);
  const ids = field("ids");
  if (!isColors(ids)) return null;
  const [power, brightness, color, colorTemp, drawing] = ["power", "brightness", "color", "color_temp", "drawing"].map(
    (key) => field(key),
  );
  const event: Applied = { kind: "applied", ids };
  if (typeof power === "boolean") event.power = power;
  if (typeof brightness === "number") event.brightness = brightness;
  if (typeof color === "string") event.color = color;
  if (typeof colorTemp === "number") event.colorTemp = colorTemp;
  if (drawing === null || isColors(drawing)) event.drawing = drawing;
  return event;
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

/** Call `listener` for each change that another page sent. Answer the function that stops it. */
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
