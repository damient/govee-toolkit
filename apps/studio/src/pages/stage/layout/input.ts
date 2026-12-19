import type { Placed, Vec3 } from "../../../core/stage.ts";
import {
  type Pt,
  changed,
  checkpoint,
  light,
  newId,
  object,
  points,
  redraw,
  shape,
  round,
  select,
  snap,
  state,
} from "./model.ts";
import { type Bend, type Resize, bendTo, resize } from "./edit.ts";
import { draftOf } from "./next.ts";
import { distanceToSegment, inside, unproject, zoom } from "./iso.ts";
import { place } from "./lamp.ts";
import { type Joint, jointTo } from "./flood.ts";
import { type Aim, aim, aimTo } from "./aim.ts";

/** The last block drawn under `s`: the one in front. */
function topAt(s: Pt): { id: string } | undefined {
  for (let n = state.hit.objects.length - 1; n >= 0; n -= 1) {
    const o = state.hit.objects[n];
    if (o && inside(s, o.hull)) return o;
  }
  return undefined;
}

type Hit = { kind: "handle"; index: number } | { kind: "aim"; id: string; point: number } | { kind: "light"; id: string; point: number | null } | { kind: "object"; id: string } | null;

function pick(s: Pt): Hit {
  for (const [index, h] of state.hit.handles.entries()) {
    if (Math.hypot(h.screen[0] - s[0], h.screen[1] - s[1]) < 9) return { kind: "handle", index };
  }
  for (let n = state.hit.lights.length - 1; n >= 0; n -= 1) {
    const l = state.hit.lights[n];
    const k = l?.arrows?.findIndex((q) => Math.hypot(q[0] - s[0], q[1] - s[1]) < 9) ?? -1;
    if (l && k >= 0) return { kind: "aim", id: l.id, point: k };
  }
  for (let n = state.hit.lights.length - 1; n >= 0; n -= 1) {
    const l = state.hit.lights[n];
    if (!l) continue;
    const b = l.box;
    if (b && s[0] >= b[0] && s[0] <= b[2] && s[1] >= b[1] && s[1] <= b[3]) return { kind: "light", id: l.id, point: null };
    const i = l.screen.findIndex((q) => Math.hypot(q[0] - s[0], q[1] - s[1]) < (l.strip === true ? 7 : l.chain === true ? 14 : 10));
    // Each light of a chain moves on its own.
    if (i >= 0 && l.chain === true) return { kind: "light", id: l.id, point: i };
    // Joint 0 moves the whole strip. Any other joint bends the link before it.
    if (i >= 0) return { kind: "light", id: l.id, point: l.strip === true && i > 0 ? i : null };
    for (let k = 1; k < l.screen.length; k += 1) {
      const [a, c] = [l.screen[k - 1], l.screen[k]];
      if (a && c && distanceToSegment(s, a, c) < 6) return { kind: "light", id: l.id, point: null };
    }
  }
  const block = topAt(s);
  return block ? { kind: "object", id: block.id } : null;
}

const clampX = (x: number): number => Math.max(0, Math.min(state.size[0], x));
const clampY = (y: number): number => Math.max(0, Math.min(state.size[1], y));

/** The top of the block under the pointer, or the floor. A hit on a side face puts the point on the nearest edge of the top. */
function surface(s: Pt, free: boolean): Vec3 {
  const hit = topAt(s);
  const block = hit ? object(hit.id) : undefined;
  if (!block) {
    const [x, y] = unproject(s[0], s[1], 0, state.view);
    return [clampX(snap(x, free)), clampY(snap(y, free)), 0];
  }
  const { position: p, size } = block;
  const z = p[2] + size[2];
  const [x, y] = unproject(s[0], s[1], z, state.view);
  const within = (v: number, i: 0 | 1): number => Math.max(p[i], Math.min(p[i] + size[i], snap(v, free)));
  return [round(within(x, 0)), round(within(y, 1)), round(z)];
}

const CURSORS = ["ew-resize", "nwse-resize", "ns-resize", "nesw-resize"];

function cursor(hit: Hit): string {
  if (!hit) return state.tool === "select" ? "default" : "crosshair";
  if (hit.kind === "aim") return "grab";
  if (hit.kind !== "handle") return "move";
  const h = state.hit.handles[hit.index];
  if (!h?.direction) return "ns-resize";
  const angle = Math.atan2(h.direction[1], h.direction[0]);
  return CURSORS[((Math.round(angle / (Math.PI / 4)) % 4) + 4) % 4] ?? "move";
}

interface Move {
  start: Pt;
  moved: Vec3[];
  origin: Vec3[];
  plane: Pt[];
  dirty: boolean;
  /** Moves up and down only, as Shift does. */
  lift?: boolean;
}

type Drag =
  | { kind: "pan"; last: Pt }
  | { kind: "draw"; start: Pt }
  | ({ kind: "resize"; dirty: boolean } & Resize)
  | ({ kind: "bend" } & Bend)
  | ({ kind: "joint"; start: Pt } & Joint)
  | ({ kind: "aim" } & Aim)
  | ({ kind: "move" } & Move);

function placeAt(s: Pt, free: boolean): void {
  const id = state.placing;
  if (id === null) return;
  checkpoint();
  state.lights = state.lights.filter((l) => l.device !== id);
  state.lights.push(place(id, surface(s, free)));
  Object.assign(state, { selection: { kind: "light", id }, tool: "select", placing: null, ghost: null });
  changed();
}

function begin(s: Pt, event: PointerEvent): Drag | null {
  if (event.button !== 0) return { kind: "pan", last: s };
  if (state.tool === "place") {
    placeAt(s, event.altKey);
    return null;
  }
  if (state.tool === "block") {
    const [x, y] = unproject(s[0], s[1], 0, state.view);
    const start: Pt = [clampX(snap(x)), clampY(snap(y))];
    state.draft = draftOf(start, start);
    redraw();
    return { kind: "draw", start };
  }
  const hit = pick(s);
  const handle = hit?.kind === "handle" ? state.hit.handles[hit.index] : undefined;
  const block = state.selection?.kind === "object" ? object(state.selection.id) : undefined;
  if (handle && block) {
    const origin = { position: [...block.position] as Vec3, size: [...block.size] as Vec3 };
    const plane = unproject(s[0], s[1], block.position[2] + block.size[2], state.view);
    return { kind: "resize", handle, start: s, target: block, dirty: false, origin, plane };
  }
  const lifted = state.selection?.kind === "light" ? light(state.selection.id) : undefined;
  if (handle?.lift !== undefined && lifted) return liftDrag(s, lifted, handle.lift);
  if (hit?.kind === "handle") return null;
  if (hit?.kind === "aim") return aimAt(s, hit.id, hit.point);
  select(hit && { kind: hit.kind, id: hit.id });
  if (!hit) return { kind: "pan", last: s };
  const target = hit.kind === "object" ? object(hit.id) : light(hit.id);
  if (!target) return null;
  if (hit.kind === "light" && hit.point !== null && "device" in target && target.path && shape(target.device) === "flood") {
    const joint = target.path[hit.point];
    if (!joint) return null;
    const plane = unproject(s[0], s[1], joint[2], state.view);
    return { kind: "joint", start: s, target, index: hit.point, origin: structuredClone(target.path), plane, dirty: false };
  }
  if (hit.kind === "light" && hit.point !== null && "device" in target && target.path) {
    return { kind: "bend", target, k: hit.point - 1, origin: structuredClone(target.path), dirty: false };
  }
  const moved = "device" in target ? points(target) : [target.position];
  return {
    kind: "move",
    start: s,
    moved,
    dirty: false,
    origin: moved.map((p) => [...p] as Vec3),
    plane: moved.map((p) => unproject(s[0], s[1], p[2], state.view)),
  };
}

function aimAt(s: Pt, id: string, point: number): Drag | null {
  select({ kind: "light", id });
  const aimed = light(id);
  return aimed ? { kind: "aim", ...aim(aimed, point, s) } : null;
}

/** A lift handle: `point` is a light of a chain, or `null` for the whole light. */
function liftDrag(s: Pt, target: Placed, point: number | null): Drag | null {
  if (point !== null && target.path) {
    const joint = target.path[point];
    if (!joint) return null;
    return { kind: "joint", start: s, target, index: point, origin: structuredClone(target.path), plane: [joint[0], joint[1]], dirty: false, lift: true };
  }
  const moved = points(target);
  return { kind: "move", start: s, moved, dirty: false, lift: true, origin: moved.map((p) => [...p] as Vec3), plane: moved.map((p) => [p[0], p[1]]) };
}

function step(drag: Drag, s: Pt, event: PointerEvent): void {
  if (drag.kind === "pan") {
    state.view.ox += s[0] - drag.last[0];
    state.view.oy += s[1] - drag.last[1];
    drag.last = s;
    redraw();
  } else if (drag.kind === "draw") {
    const [x, y] = unproject(s[0], s[1], 0, state.view);
    if (state.draft) state.draft = draftOf(drag.start, [clampX(snap(x)), clampY(snap(y))]);
    redraw();
  } else if (drag.kind === "bend") {
    bendTo(drag, s);
  } else if (drag.kind === "aim") {
    aimTo(drag, s, event);
  } else if (drag.kind === "joint") {
    jointTo(drag, s, drag.start, event);
  } else {
    if (!drag.dirty) {
      checkpoint();
      drag.dirty = true;
    }
    if (drag.kind === "resize") resize(drag, s, event.altKey);
    else moveTo(drag, s, event);
    changed({ save: false });
  }
}

/** Shift, or a lift handle, moves up and down. Alt turns the snap off. */
function moveTo(drag: Move, s: Pt, event: PointerEvent): void {
  for (const [i, p] of drag.moved.entries()) {
    const o = drag.origin[i];
    const plane = drag.plane[i];
    if (!o || !plane) continue;
    if (event.shiftKey || drag.lift === true) {
      p[2] = Math.max(0, snap(o[2] + (drag.start[1] - s[1]) / state.view.scale, event.altKey));
      continue;
    }
    const [x, y] = unproject(s[0], s[1], o[2], state.view);
    p[0] = snap(o[0] + x - plane[0], event.altKey);
    p[1] = snap(o[1] + y - plane[1], event.altKey);
  }
}

function finish(drag: Drag | null): void {
  if (drag?.kind === "draw" && state.draft) {
    checkpoint();
    const d = state.draft;
    const id = newId(d.kind ?? d.label);
    state.objects.push({ ...d, id });
    // A room holds one screen at most.
    if (d.kind === "screen") state.next.kind = "block";
    Object.assign(state, { selection: { kind: "object", id }, draft: null, tool: "select" });
    changed();
  } else if (drag && drag.kind !== "pan" && drag.kind !== "draw" && drag.dirty) {
    changed();
  }
}

/** The input of the layout. `editing` false keeps pan and zoom only: the scene view. */
export function install(canvas: HTMLCanvasElement, signal: AbortSignal, editing = true): void {
  let drag: Drag | null = null;
  const at = (event: MouseEvent): Pt => {
    const r = canvas.getBoundingClientRect();
    return [event.clientX - r.left, event.clientY - r.top];
  };
  const options = { signal };
  canvas.addEventListener("contextmenu", (event) => {
    event.preventDefault();
  }, options);
  canvas.addEventListener("pointerdown", (event) => {
    const s = at(event);
    canvas.setPointerCapture(event.pointerId);
    drag = editing ? begin(s, event) : { kind: "pan", last: s };
  }, options);
  canvas.addEventListener("pointermove", (event) => {
    const s = at(event);
    if (editing && state.tool === "place" && state.placing !== null && !drag) {
      state.ghost = place(state.placing, surface(s, event.altKey));
      redraw();
    }
    if (drag) step(drag, s, event);
    else if (editing) canvas.style.cursor = cursor(pick(s));
  }, options);
  canvas.addEventListener("pointerup", () => {
    finish(drag);
    drag = null;
  }, options);
  canvas.addEventListener("pointerleave", () => {
    if (!state.ghost) return;
    state.ghost = null;
    redraw();
  }, options);
  canvas.addEventListener("wheel", (event) => {
    event.preventDefault();
    zoom(state.view, at(event), event.deltaY);
    redraw();
  }, { signal, passive: false });
}
