import type { Block, Fixture, Floor, Foliage, Leaf, Placed, Stage, Vec3 } from "../../../core/stage.ts";
import type { Kind, Solid } from "./furniture.ts";
import type { Drawing } from "./draw.ts";
import { holdAim } from "./angles.ts";

export type Pt = [number, number];

export const SNAP = 0.05;

/** A point that no pointer reaches: the tip of an arrow that points at the viewer. */
export const NOWHERE: Pt = [Number.NaN, Number.NaN];
/** Below this length on the screen, in pixels, an arrow points at the viewer and does not show. */
export const SHORT = 2;

export const BLOCK = { label: "block", size: [0.25, 0.25, 0.25] as Vec3, color: "#8b8f98" };

export interface View {
  /** Quarter turns about `z`. */
  rot: number;
  /** Pixels per metre. */
  scale: number;
  ox: number;
  oy: number;
  /** The perspective of a side view, from its last frame. `null` in the iso view. */
  lens: Lens | null;
  /** The zoom and the pan of a side view on the screen, in pixels. */
  side: { k: number; dx: number; dy: number };
}

/** A perspective camera, as the 3D view drew its last frame. */
export interface Lens {
  /** Room space to clip space, 16 values by column. */
  clip: number[];
  /** Clip space to room space. */
  inverse: number[];
  width: number;
  height: number;
  /** The axis that runs away from the viewer: a drag keeps it. */
  depth: 0 | 1;
}

/** The view of a new room: the iso view, not zoomed. Turn 3 puts the front (+x) at the bottom right and the left side (-y) at the bottom left. */
export const freshView = (): View => ({ rot: 3, scale: 100, ox: 0, oy: 0, lens: null, side: { k: 1, dx: 0, dy: 0 } });

/** The iso view or a side, which edit the room, or a camera block as `camera:<id>`, which only shows it. */
export type Look = "iso" | "front" | "right" | "back" | "left" | `camera:${string}`;

export type Selection = { kind: "object"; id: string } | { kind: "light"; id: string } | null;
export type Member = NonNullable<Selection>;

export interface Handle {
  axis: number;
  side: number;
  screen: Pt;
  direction?: Pt;
  /** A handle that lifts the selected light: the index of a light of a chain, or `null` for the whole light. */
  lift?: number | null;
}

export interface LightHit {
  id: string;
  screen: Pt[];
  box?: [number, number, number, number];
  strip?: boolean;
  /** A free path: once the light is selected, each joint moves on its own. */
  free?: boolean;
  /** A chain of lights: each point is one light, which moves on its own. */
  chain?: boolean;
  /** The tip of the chevron of a lamp, or of each light of a chain: a drag on it aims the light. */
  arrows?: Pt[];
}

export interface Hits {
  /** The block in front at a point of the screen. */
  block: (s: Pt) => string | null;
  lights: LightHit[];
  handles: Handle[];
}

export type Tool = "select" | "block" | "place" | "view" | "group" | "draw";

export const state = {
  /** Empty for a room that the server does not have yet. */
  room: "",
  name: "",
  /** `undefined`: the default output. */
  audio: undefined as string | undefined,
  size: [4, 3.5, 2.5] as Vec3,
  outdoor: false,
  floor: "flat" as Floor,
  objects: [] as Block[],
  lights: [] as Placed[],
  /** Lights that left the room. The file keeps them, the view does not show them. */
  away: [] as Placed[],
  devices: [] as Fixture[],
  view: freshView(),
  look: "iso" as Look,
  selection: null as Selection,
  /** What the group tool holds. A drag on one of them moves them all. */
  group: [] as Member[],
  /** The frame that the group tool draws, from its first corner to the pointer. */
  marquee: null as [Pt, Pt] | null,
  tool: "select" as Tool,
  placing: null as string | null,
  draft: null as Block | null,
  ghost: null as Placed | null,
  /** The strip that the user draws line by line: `draw.ts`. */
  drawing: null as Drawing | null,
  /** The joint of a free path that a click picked: Delete takes it away. */
  joint: null as { id: string; index: number } | null,
  hit: { block: () => null, lights: [], handles: [] } as Hits,
  /** The Scene view: each light shows as its lit pixels, and no light or object shows its name. */
  lit: false,
  choosing: false,
  /** What the block tool draws. */
  next: { kind: "block" as Kind, shape: "box" as Solid, hollow: false, wall: 0.05, levels: 4, leaves: true, foliage: "round" as Foliage, leaf: "broad" as Leaf, trunk: 0.7, width: 0.8, crown: 1.3 },
};

type Event = "render" | "panel" | "save";
const listeners: Record<Event, (() => void)[]> = { render: [], panel: [], save: [] };

export function on(event: Event, run: () => void): void {
  listeners[event].push(run);
}

function emit(event: Event): void {
  for (const run of listeners[event]) run();
}

export function redraw(): void {
  emit("render");
}

export function changed({ panel = true, save = true } = {}): void {
  emit("render");
  if (panel) emit("panel");
  if (save) emit("save");
}

export function select(selection: Selection): void {
  state.selection = selection;
  state.joint = null;
  changed({ save: false });
}

const past: string[] = [];
const future: string[] = [];
const snapshot = (): string => JSON.stringify({ name: state.name, audio: state.audio ?? null, size: state.size, outdoor: state.outdoor, floor: state.floor, objects: state.objects, lights: state.lights, away: state.away, devices: state.devices });

export const device = (id: string): Fixture | undefined => state.devices.find((d) => d.id === id);
export const light = (id: string): Placed | undefined => state.lights.find((l) => l.device === id);
export const object = (id: string): Block | undefined => state.objects.find((o) => o.id === id);

export function points(l: Placed): Vec3[] {
  if (l.path) return l.path;
  return l.position ? [l.position] : [];
}

const same = (a: Member, b: Member): boolean => a.kind === b.kind && a.id === b.id;
export const inGroup = (m: Member): boolean => state.group.some((g) => same(g, m));
/** The selection or a member of the group: the views mark it. */
export const marked = (m: Member): boolean => (state.selection !== null && same(state.selection, m)) || inGroup(m);
const exists = (m: Member): boolean => (m.kind === "object" ? object(m.id) : light(m.id)) !== undefined;

export function selected(): Block | Placed | undefined {
  const s = state.selection;
  if (!s) return undefined;
  return s.kind === "object" ? object(s.id) : light(s.id);
}

function restore(text: string): void {
  const saved: unknown = JSON.parse(text);
  if (typeof saved !== "object" || saved === null) return;
  Object.assign(state, saved);
  if (!selected()) state.selection = null;
  state.group = state.group.filter(exists);
  changed();
}

export function checkpoint(): void {
  past.push(snapshot());
  if (past.length > 200) past.shift();
  future.length = 0;
}

export function undo(): void {
  const last = past.pop();
  if (last === undefined) return;
  future.push(snapshot());
  restore(last);
}

export function redo(): void {
  const next = future.pop();
  if (next === undefined) return;
  past.push(snapshot());
  restore(next);
}

export function remove(selection: NonNullable<Selection>): void {
  if (selection.kind === "object") state.objects = state.objects.filter((o) => o.id !== selection.id);
  else state.lights = state.lights.filter((l) => l.device !== selection.id);
  if (state.selection?.id === selection.id) state.selection = null;
  state.group = state.group.filter((m) => !same(m, selection));
}

export function newId(name: string): string {
  const base = name.toLowerCase().replaceAll(/[^a-z0-9]+/gu, "-").replaceAll(/^-|-$/gu, "") || "block";
  let n = 1;
  while (object(`${base}-${n}`)) n += 1;
  return `${base}-${n}`;
}

export const round = (v: number): number => Math.round(v * 1000) / 1000;
export const snap = (v: number, free = false): number => (free ? round(v) : round(Math.round(v / SNAP) * SNAP));

export type Shape = "bulb" | "lamp" | "strip" | "flood" | "point";

/** The shape that a family is drawn in. A strip needs a length to draw its chain. */
export const SHAPES: Record<string, Shape> = {
  "rgbww-bulb": "bulb",
  "rgbic-table-lamp": "lamp",
  "rgbic-neon-rope": "strip",
  "rgbic-strip": "strip",
};
/** The shape of a listed model, by the category of the LAN list. Its family is the generic one of the listing. */
export const CATEGORIES: Record<string, Shape> = {
  "LED Bulbs": "bulb",
  "RGBIC Strip Lights": "strip",
  "RGB Strip Lights": "strip",
  "Strip Lights": "strip",
  "Neon Rope Light": "strip",
};

export function shape(id: string): Shape {
  const d = device(id);
  if (d?.chain) return "flood";
  const kind = SHAPES[d?.family ?? ""] ?? CATEGORIES[d?.category ?? ""] ?? "point";
  return kind === "strip" && (d?.length ?? null) === null ? "point" : kind;
}

export function label(id: string): string {
  const d = device(id);
  return d?.name ?? d?.sku ?? id;
}

export function hue(id: string): number {
  let h = 0;
  for (const c of id) h = (h * 31 + (c.codePointAt(0) ?? 0)) % 360;
  return h;
}

/** Clears the history and turns the view back to its first angle. */
export function open(stage: Stage, devices: Fixture[], fit: (l: Placed) => Placed, name = "", audio?: string): void {
  const ids = new Set(devices.map((d) => d.id));
  Object.assign(state, {
    room: stage.room,
    name,
    audio,
    choosing: false,
    size: [...stage.size],
    outdoor: stage.outdoor === true,
    floor: stage.floor ?? "flat",
    objects: structuredClone(stage.objects),
    devices,
    selection: null, group: [], marquee: null,
    tool: "select", placing: null, draft: null, ghost: null, drawing: null, joint: null,
    view: freshView(),
    look: "iso",
  });
  for (const o of state.objects) holdAim(o, state.size);
  state.lights = stage.lights.filter((l) => ids.has(l.device)).map((l) => fit(structuredClone(l)));
  state.away = stage.lights.filter((l) => !ids.has(l.device));
  past.length = 0;
  future.length = 0;
}

/** Give the room other lights. A light that leaves keeps its place in `away` and gets it back when it returns. */
export function regroup(devices: Fixture[], fit: (l: Placed) => Placed): void {
  const ids = new Set(devices.map((d) => d.id));
  const back = state.away.filter((l) => ids.has(l.device)).map((l) => fit(structuredClone(l)));
  const all = [...state.lights, ...state.away.filter((l) => !ids.has(l.device))];
  Object.assign(state, { devices, placing: null, ghost: null, tool: state.tool === "place" ? "select" : state.tool });
  state.lights = [...all.filter((l) => ids.has(l.device)), ...back];
  state.away = all.filter((l) => !ids.has(l.device));
  if (state.selection?.kind === "light" && !ids.has(state.selection.id)) state.selection = null;
  state.group = state.group.filter(exists);
}

/** The stage to save. A light that the user draws again keeps its old placement until the drawing ends. */
export function current(): Stage {
  return { room: state.room, size: state.size, ...(state.outdoor ? { outdoor: true } : {}), ...(state.floor === "flat" ? {} : { floor: state.floor }), objects: state.objects, lights: [...state.lights, ...state.away, ...(state.drawing?.before ? [state.drawing.before] : [])] };
}

export function close(): void {
  for (const list of Object.values(listeners)) list.length = 0;
}
