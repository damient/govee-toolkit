import { type Handle, type LightHit, type Pt, light, points, state } from "./model.ts";
import type { Paint } from "./paint.ts";
import { centerOf, faceHeight } from "./flood.ts";

/** The length of the stem between a light and its lift handle, in pixels. */
const STEM = 26;

const cm = (v: number): number => Math.round(v * 100);

/** One handle above the selected light, or one above each light of a chain. A drag on a handle changes the height only. */
export function liftHandles(ctx: CanvasRenderingContext2D, hit: LightHit | undefined, p: Paint): Handle[] {
  const l = state.selection?.kind === "light" ? light(state.selection.id) : undefined;
  if (!l || !hit || state.lit) return [];
  const first = hit.screen[0];
  const anchors: { lift: number | null; at: Pt; z: number }[] =
    hit.chain === true
      ? hit.screen.map((at, i) => {
          const joint = l.path?.[i] ?? [0, 0, 0];
          return { lift: i, at: [at[0], at[1] - faceHeight(centerOf(joint)) / 2], z: joint[2] };
        })
      : first
        ? [{ lift: null, at: hit.box ? [(hit.box[0] + hit.box[2]) / 2, hit.box[1]] : first, z: points(l)[0]?.[2] ?? 0 }]
        : [];
  ctx.font = "10px 'IBM Plex Mono', ui-monospace, monospace";
  return anchors.map(({ lift, at, z }) => {
    const screen: Pt = [at[0], at[1] - STEM];
    ctx.strokeStyle = p.accent;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(...at);
    ctx.lineTo(...screen);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(screen[0], screen[1], 5.5, 0, Math.PI * 2);
    ctx.fillStyle = p.accent;
    ctx.fill();
    ctx.strokeStyle = "rgba(0,0,0,0.7)";
    ctx.stroke();
    ctx.fillStyle = p.text;
    ctx.fillText(`${cm(z)} cm`, screen[0] + 9, screen[1] + 3);
    return { axis: 2, side: 1, screen, lift };
  });
}
