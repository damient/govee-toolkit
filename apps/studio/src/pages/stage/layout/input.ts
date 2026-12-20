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
import { single } from "./furniture.ts";
import { distanceToSegment, pan, slide, unproject, zoom } from "./iso.ts";
import { faceAt } from "./ray.ts";
import { drawAt, drawHover, startDrawing } from "./draw.ts";
import { dropJoint } from "./free.ts";
import { type Move, moveTo, moving } from "./move.ts";
import { type GroupDrag, frameEnd, frameTo, groupBegin, toggle } from "./group.ts";
import { place } from "./lamp.ts";
import { type Joint, jointTo } from "./flood.ts";
import { type Aim, aim, aimTo } from "./aim.ts";

/** The block in front under `s`. */
function topAt(s: Pt): { id: string } | undefined {
  const id = state.hit.block(s);
  return id === null ? undefined : { id };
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
    const i = l.screen.findIndex((q) => Math.hypot(q[0] - s[0], q[1] - s[1]) < (l.strip === true || l.free === true ? 7 : l.chain === true ? 14 : 10));
    // Each light of a chain, and each joint of a selected free path, moves on its own.
    if (i >= 0 && (l.chain === true || l.free === true)) return { kind: "light", id: l.id, point: i };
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

type Drag =
  | { kind: "pan"; last: Pt }
  | { kind: "tap"; last: Pt; at: Pt; alt: boolean; moved: boolean }
  | { kind: "draw"; start: Pt }
  | ({ kind: "resize"; dirty: boolean } & Resize)
  | ({ kind: "bend" } & Bend)
  | ({ kind: "joint"; start: Pt } & Joint)
  | ({ kind: "aim" } & Aim)
  | ({ kind: "move" } & Move)
  | GroupDrag;

/** A point of the drawing: on the face under the pointer in the iso view, on the plane of the last joint in a side view. */
function drawPoint(s: Pt, free: boolean): Vec3 {
  const last = state.drawing?.path.at(-1);
  if (last && state.view.lens) {
    const [x, y, z] = slide(s, last, state.view);
    return [round(x), round(y), round(z)];
  }
  return faceAt(s, free) ?? surface(s, free);
}

function placeAt(s: Pt, free: boolean): void {
  const id = state.placing;
  if (id === null) return;
  if (shape(id) === "strip") {
    startDrawing(id, faceAt(s, free) ?? surface(s, free));
    return;
  }
  checkpoint();
  state.lights = state.lights.filter((l) => l.device !== id);
  state.lights.push(place(id, surface(s, free)));
  Object.assign(state, { selection: { kind: "light", id }, tool: "select", placing: null, ghost: null });
  changed();
}

/** A right click on a joint of a selected free path takes it away. True when it did. */
function rightClick(s: Pt): boolean {
  const hit = pick(s);
  if (hit?.kind !== "light" || hit.point === null || light(hit.id)?.free !== true) return false;
  dropJoint(hit.id, hit.point);
  return true;
}

function toolClick(s: Pt, alt: boolean): void {
  if (state.tool === "place") placeAt(s, alt);
  else drawAt((state.drawing?.path.length ?? 0) > 0 ? drawPoint(s, alt) : (faceAt(s, alt) ?? surface(s, alt)));
}

/** Pixels: a drag moves the view, and the place tool and the draw tool take a click without a move alone. */
const TAP = 4;

function begin(s: Pt, event: PointerEvent): Drag | null {
  if (event.button === 2 && rightClick(s)) return null;
  if (event.button !== 0) return { kind: "pan", last: s };
  if (state.tool === "place" || state.tool === "draw") return { kind: "tap", last: s, at: s, alt: event.altKey, moved: false };
  if (state.tool === "block") {
    const [x, y] = unproject(s[0], s[1], 0, state.view);
    const start: Pt = [clampX(snap(x)), clampY(snap(y))];
    state.draft = draftOf(start, start);
    redraw();
    return { kind: "draw", start };
  }
  const hit = pick(s);
  if (state.tool === "group") {
    const member = hit && hit.kind !== "handle" ? { kind: hit.kind === "object" ? ("object" as const) : ("light" as const), id: hit.id } : null;
    return groupBegin(s, member, event.shiftKey);
  }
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
  const own = "device" in target && (shape(target.device) === "flood" || target.free === true);
  if (hit.kind === "light" && hit.point !== null && "device" in target && target.path && own) {
    const joint = target.path[hit.point];
    if (!joint) return null;
    const plane = unproject(s[0], s[1], joint[2], state.view);
    return { kind: "joint", start: s, target, index: hit.point, origin: structuredClone(target.path), plane, dirty: false };
  }
  if (hit.kind === "light" && hit.point !== null && "device" in target && target.path) {
    return { kind: "bend", target, k: hit.point - 1, origin: structuredClone(target.path), dirty: false };
  }
  const keep = "device" in target && target.free === true;
  return { kind: "move", ...moving("device" in target ? points(target) : [target.position], s), ...(keep ? { keep } : {}) };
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
  return { kind: "move", ...moving(points(target), s), lift: true, ...(target.free === true ? { keep: true } : {}) };
}

function step(drag: Drag, s: Pt, event: PointerEvent): void {
  if (drag.kind === "tap") drag.moved ||= Math.hypot(s[0] - drag.at[0], s[1] - drag.at[1]) > TAP;
  if (drag.kind === "pan" || drag.kind === "tap") {
    if (drag.kind === "pan" || drag.moved) pan(state.view, s[0] - drag.last[0], s[1] - drag.last[1]);
    drag.last = s;
    redraw();
  } else if (drag.kind === "draw") {
    const [x, y] = unproject(s[0], s[1], 0, state.view);
    if (state.draft) state.draft = draftOf(drag.start, [clampX(snap(x)), clampY(snap(y))]);
    redraw();
  } else if (drag.kind === "frame") {
    frameTo(s);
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

function finish(drag: Drag | null): void {
  if (drag?.kind === "tap" && !drag.moved) toolClick(drag.at, drag.alt);
  else if (drag?.kind === "draw" && state.draft) {
    checkpoint();
    const d = state.draft;
    const id = newId(d.kind ?? d.label);
    state.objects.push({ ...d, id });
    if (single(d.kind ?? "block")) state.next.kind = "block";
    Object.assign(state, { selection: { kind: "object", id }, draft: null, tool: "select" });
    changed();
  } else if (drag?.kind === "frame") {
    frameEnd(drag);
  } else if (drag?.kind === "move" && !drag.dirty && "toggle" in drag && drag.toggle !== undefined) {
    toggle(drag.toggle);
  } else if (drag?.kind === "joint" && !drag.dirty && drag.target.free === true) {
    // A click on a joint of a free path picks it, for Delete.
    state.joint = { id: drag.target.device, index: drag.index };
    changed({ save: false });
  } else if (drag && drag.kind !== "pan" && drag.kind !== "tap" && drag.kind !== "draw" && drag.dirty) {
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
    if (editing && state.tool === "draw" && !drag) drawHover(drawPoint(s, event.altKey));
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
