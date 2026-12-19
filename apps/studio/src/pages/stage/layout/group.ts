import type { Vec3 } from "../../../core/stage.ts";
import { type Member, type Pt, changed, inGroup, light, object, points, redraw, state } from "./model.ts";
import { type Move, moving } from "./move.ts";
import type { Paint } from "./paint.ts";
import { project } from "./iso.ts";

/** A drag of the group tool: a frame from `start`, or a move of the group. */
export type GroupDrag = { kind: "frame"; start: Pt; add: boolean } | ({ kind: "move"; toggle?: Member } & Move);

const same = (m: Member): ((g: Member) => boolean) => (g) => g.kind === m.kind && g.id === m.id;

export function toggle(m: Member): void {
  state.group = inGroup(m) ? state.group.filter((g) => !same(m)(g)) : [...state.group, m];
  changed({ save: false });
}

/** Each position of a block and each point of a light of the group: a move changes them in place. */
function groupPoints(): Vec3[] {
  return state.group.flatMap((m) => {
    if (m.kind === "object") {
      const o = object(m.id);
      return o ? [o.position] : [];
    }
    const l = light(m.id);
    return l ? points(l) : [];
  });
}

/**
 * A press on a member moves the group, and a click without a drag takes it out.
 * A press on another block or light adds it and moves the group. A press on the floor starts a frame: Shift adds to the group.
 */
export function groupBegin(s: Pt, member: Member | null, shift: boolean): GroupDrag {
  state.selection = null;
  if (!member) {
    if (!shift) state.group = [];
    state.marquee = [s, s];
    redraw();
    return { kind: "frame", start: s, add: shift };
  }
  const had = inGroup(member);
  if (!had) state.group = [...state.group, member];
  changed({ save: false });
  const keep = state.group.some((m) => m.kind === "light" && light(m.id)?.free === true);
  return { kind: "move", ...moving(groupPoints(), s), ...(keep ? { keep } : {}), ...(had ? { toggle: member } : {}) };
}

export function frameTo(s: Pt): void {
  if (state.marquee) state.marquee = [state.marquee[0], s];
  redraw();
}

const middle = (p: Vec3, size: Vec3): Vec3 => [p[0] + size[0] / 2, p[1] + size[1] / 2, p[2] + size[2] / 2];

/** The blocks whose middle and the lights with a point inside the frame join the group. */
export function frameEnd(drag: { start: Pt; add: boolean }): void {
  const [a, b] = state.marquee ?? [drag.start, drag.start];
  const inside = (q: Pt): boolean =>
    q[0] >= Math.min(a[0], b[0]) && q[0] <= Math.max(a[0], b[0]) && q[1] >= Math.min(a[1], b[1]) && q[1] <= Math.max(a[1], b[1]);
  const found: Member[] = [
    ...state.objects.filter((o) => inside(project(middle(o.position, o.size), state.view))).map((o): Member => ({ kind: "object", id: o.id })),
    ...state.hit.lights.filter((h) => h.screen.some(inside)).map((h): Member => ({ kind: "light", id: h.id })),
  ];
  const base = drag.add ? state.group : [];
  state.group = [...base, ...found.filter((m) => !base.some(same(m)))];
  state.marquee = null;
  changed({ save: false });
}

export function drawFrame(ctx: CanvasRenderingContext2D, p: Paint): void {
  if (!state.marquee) return;
  const [a, b] = state.marquee;
  ctx.save();
  ctx.strokeStyle = p.accent;
  ctx.setLineDash([4, 3]);
  ctx.lineWidth = 1;
  ctx.strokeRect(Math.min(a[0], b[0]) + 0.5, Math.min(a[1], b[1]) + 0.5, Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1]));
  ctx.restore();
}
