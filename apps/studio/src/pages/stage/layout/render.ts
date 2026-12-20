// The overlay of the iso view: names, handles, chevrons and the targets of the pointer. The 3D view under it draws the room.

import type { Block, Vec3 } from "../../../core/stage.ts";
import { project } from "./iso.ts";
import { type Handle, type LightHit, type Pt, object, state } from "./model.ts";
import { drawFrame } from "./group.ts";
import type { Paint } from "./paint.ts";
import { drawLight, drawPath, drop } from "./lights.ts";
import { liftHandles } from "./lift.ts";
import { t } from "../../../core/i18n.ts";

const cm = (v: number): number => Math.round(v * 100);

function drawAxes(ctx: CanvasRenderingContext2D): void {
  ctx.font = "11px 'IBM Plex Mono', ui-monospace, monospace";
  for (const [end, name, color] of [
    [[0.6, 0, 0], "x", "#e06c75"],
    [[0, 0.6, 0], "y", "#98c379"],
    [[0, 0, 0.6], "z", "#61afef"],
  ] as [Vec3, string, string][]) {
    const e = project(end, state.view);
    ctx.fillStyle = color;
    ctx.fillText(name, e[0] + 4, e[1] + 4);
  }
}

/** An arrow on the floor out of the middle of the +x edge, the front of the room, and its name. The iso view only: a side view names its side. */
function drawFront(ctx: CanvasRenderingContext2D, p: Paint): void {
  if (state.view.lens) return;
  const [w, d] = state.size;
  const from = project([w + 0.15, d / 2, 0], state.view);
  const to = project([w + 0.65, d / 2, 0], state.view);
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const length = Math.hypot(dx, dy) || 1;
  const [ux, uy] = [dx / length, dy / length];
  const head = 7;
  ctx.strokeStyle = p.muted;
  ctx.fillStyle = p.muted;
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.moveTo(...from);
  ctx.lineTo(to[0] - ux * head, to[1] - uy * head);
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(...to);
  ctx.lineTo(to[0] - ux * head * 1.6 - uy * head, to[1] - uy * head * 1.6 + ux * head);
  ctx.lineTo(to[0] - ux * head * 1.6 + uy * head, to[1] - uy * head * 1.6 - ux * head);
  ctx.closePath();
  ctx.fill();
  ctx.font = "11px 'IBM Plex Sans', system-ui, sans-serif";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(t("stage.side.front"), to[0] + ux * 18, to[1] + uy * 18);
  ctx.textAlign = "start";
  ctx.textBaseline = "alphabetic";
}

/** The label of a block, on the middle of its top, when it fits in the width of the top on the screen. */
function drawLabel(ctx: CanvasRenderingContext2D, o: Block): void {
  if (o.label === "") return;
  const [x, y, z] = o.position;
  const [w, d, h] = o.size;
  const top = [project([x, y, z + h], state.view), project([x + w, y, z + h], state.view), project([x + w, y + d, z + h], state.view), project([x, y + d, z + h], state.view)];
  const room = Math.max(...top.map((c) => c[0])) - Math.min(...top.map((c) => c[0])) - 8;
  if (ctx.measureText(o.label).width >= room) return;
  const [cx, cy] = project([x + w / 2, y + d / 2, z + h], state.view);
  ctx.fillStyle = "rgba(0,0,0,0.7)";
  ctx.textAlign = "center";
  ctx.fillText(o.label, cx, cy + 4);
  ctx.textAlign = "start";
}

/** One handle per side face, on the edge of the top, and one above the top for the height. */
function drawHandles(ctx: CanvasRenderingContext2D, p: Paint): Handle[] {
  const o = state.selection?.kind === "object" ? object(state.selection.id) : undefined;
  // A screen takes its size from its diagonal and its ratio, a camera has a fixed size: they have no handle.
  if (!o || o.kind === "screen" || o.kind === "camera") return [];
  const [x, y, z] = o.position;
  const [w, d, h] = o.size;
  const top = z + h;
  const faces: { axis: number; side: number; at: Vec3 }[] = [
    { axis: 0, side: -1, at: [x, y + d / 2, top] },
    { axis: 0, side: 1, at: [x + w, y + d / 2, top] },
    { axis: 1, side: -1, at: [x + w / 2, y, top] },
    { axis: 1, side: 1, at: [x + w / 2, y + d, top] },
  ];
  const handles: Handle[] = faces.map((f) => {
    const screen = project(f.at, state.view);
    const next: Vec3 = [...f.at];
    next[f.axis] = (next[f.axis] ?? 0) + 1;
    const far = project(next, state.view);
    return { axis: f.axis, side: f.side, screen, direction: [far[0] - screen[0], far[1] - screen[1]] };
  });
  const center = project([x + w / 2, y + d / 2, top], state.view);
  const lift: Pt = [center[0], center[1] - 26];
  handles.push({ axis: 2, side: 1, screen: lift });
  const text = `${cm(w)} × ${cm(d)} × ${cm(h)} cm`;
  ctx.font = "11px 'IBM Plex Mono', ui-monospace, monospace";
  const width = ctx.measureText(text).width;
  const [tx, ty] = [lift[0] - width / 2, lift[1] - 14];
  ctx.fillStyle = "rgba(0, 0, 0, 0.6)";
  ctx.beginPath();
  ctx.roundRect(tx - 5, ty - 12, width + 10, 17, 4);
  ctx.fill();
  ctx.fillStyle = "#fff";
  ctx.fillText(text, tx, ty);
  ctx.strokeStyle = p.accent;
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.moveTo(...center);
  ctx.lineTo(...lift);
  ctx.stroke();
  for (const hd of handles) {
    ctx.beginPath();
    if (hd.axis === 2) ctx.arc(hd.screen[0], hd.screen[1], 5.5, 0, Math.PI * 2);
    else ctx.rect(hd.screen[0] - 5, hd.screen[1] - 5, 10, 10);
    ctx.fillStyle = p.accent;
    ctx.fill();
    ctx.strokeStyle = "rgba(0,0,0,0.7)";
    ctx.stroke();
  }
  return handles;
}

/** `pick` gives the block in front at a point of the screen, from the 3D view. */
export function render(ctx: CanvasRenderingContext2D, width: number, height: number, p: Paint, pick: (s: Pt) => string | null): void {
  ctx.clearRect(0, 0, width, height);
  drawFront(ctx, p);
  const lights = new Map<string, LightHit>();
  if (!state.lit) {
    drawAxes(ctx);
    ctx.font = "11px 'IBM Plex Sans', system-ui, sans-serif";
    for (const o of state.objects) drawLabel(ctx, o);
    const chosen = state.selection?.kind === "object" ? object(state.selection.id) : undefined;
    if (chosen) drop(ctx, [chosen.position[0] + chosen.size[0] / 2, chosen.position[1] + chosen.size[1] / 2, chosen.position[2]], p);
  }
  for (const l of state.lights) lights.set(l.device, drawLight(ctx, l, p));
  drawFrame(ctx, p);
  if (!state.lit) drawPath(ctx, p);
  const chosen = state.selection?.kind === "light" ? lights.get(state.selection.id) : undefined;
  const handles = state.lit ? [] : [...drawHandles(ctx, p), ...liftHandles(ctx, chosen, p)];
  state.hit = { block: pick, lights: state.lights.flatMap((l) => lights.get(l.device) ?? []), handles };
}
