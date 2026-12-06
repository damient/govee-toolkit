// `/api/live`: the server keeps the grids of Live, so every client shows the same ones.

import { request, send } from "./http.ts";

/** `basic`: a basic scene. `stage`: a Stage scene, of a track or of no track. `track`: a track alone. `action`: an action. */
export type PadKind = "basic" | "stage" | "track" | "action";

/** `on` and `off` apply to every light, `pause` and `stop` to the player. */
export type PadAction = "on" | "off" | "pause" | "stop";

export const ACTIONS: readonly PadAction[] = ["on", "off", "pause", "stop"];

export interface Pad {
  /** The cell, row by row from the top left: `row * columns + column`. */
  at: number;
  kind: PadKind;
  /** The scene ID, for `basic` and `stage`. */
  scene?: string;
  /** The track ID, for `track`, and for a `stage` scene of a track. */
  track?: string;
  /** The action, for `action`. */
  action?: PadAction;
}

export interface Grid {
  /** Empty until the server gives one. */
  id: string;
  name: string;
  columns: number;
  rows: number;
  pads: Pad[];
}

/** The most columns and the most rows of a grid. The server refuses more. */
export const SIDE = 8;

/** The longest grid name, in characters. The server refuses a longer one. */
export const NAME_MAX = 64;

type Body = Record<string, unknown>;
const isObject = (value: unknown): value is Body => typeof value === "object" && value !== null;
const optional = (body: Body, key: string): boolean => !(key in body) || typeof body[key] === "string";

/** What a pad plays, with no cell: an item of the panel that a drag carries. */
export function isTarget(value: unknown): value is Omit<Pad, "at"> {
  if (!isObject(value)) return false;
  const action = !("action" in value) || ACTIONS.some((item) => item === value["action"]);
  return ["basic", "stage", "track", "action"].includes(String(value["kind"])) && optional(value, "scene") && optional(value, "track") && action;
}

function isPad(value: unknown): value is Pad {
  return isObject(value) && typeof value["at"] === "number" && isTarget(value);
}

function isGrid(value: unknown): value is Grid {
  if (!isObject(value) || typeof value["id"] !== "string" || typeof value["name"] !== "string") return false;
  if (typeof value["columns"] !== "number" || typeof value["rows"] !== "number") return false;
  const pads = value["pads"];
  return Array.isArray(pads) && pads.every((pad) => isPad(pad));
}

function answer(body: unknown): Grid[] {
  const list = isObject(body) && Array.isArray(body["grids"]) ? body["grids"] : [];
  return list.filter((item) => isGrid(item));
}

export async function loadGrids(): Promise<Grid[]> {
  return answer(await request("/api/live"));
}

const path = (id: string): string => `/api/live/grids/${encodeURIComponent(id)}`;

/** The server adds `grid` at the end and gives it an ID. Answer every grid. */
export async function addGrid(grid: Omit<Grid, "id">): Promise<Grid[]> {
  return answer(await send("/api/live/grids", "POST", JSON.stringify(grid)));
}

/** `grid` replaces the grid of its `id`, in its place. Answer every grid. */
export async function saveGrid(grid: Grid): Promise<Grid[]> {
  const { id, ...rest } = grid;
  return answer(await send(path(id), "PUT", JSON.stringify(rest)));
}

export async function deleteGrid(id: string): Promise<Grid[]> {
  return answer(await request(path(id), { method: "DELETE" }));
}

/** Put `pad` in its cell of `grid`, or empty the cell `at` for `null`. */
export function withPad(grid: Grid, at: number, pad: Omit<Pad, "at"> | null): Grid {
  const pads = grid.pads.filter((kept) => kept.at !== at);
  if (pad !== null) pads.push({ ...pad, at });
  return { ...grid, pads };
}

/** Swap the content of the cells `from` and `to`. */
export function movePad(grid: Grid, from: number, to: number): Grid {
  const pads = grid.pads.map((pad) => {
    if (pad.at === from) return { ...pad, at: to };
    if (pad.at === to) return { ...pad, at: from };
    return pad;
  });
  return { ...grid, pads };
}

/** `grid` with a new size: a pad outside the new size goes. */
export function resized(grid: Grid, columns: number, rows: number): Grid {
  const pads = grid.pads.flatMap((pad) => {
    const row = Math.floor(pad.at / grid.columns);
    const column = pad.at % grid.columns;
    return row < rows && column < columns ? [{ ...pad, at: row * columns + column }] : [];
  });
  return { ...grid, columns, rows, pads };
}
