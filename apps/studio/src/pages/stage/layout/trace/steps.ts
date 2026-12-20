// The steps of a trace: take the photo, line up the room with its corners on it, then trace the light. The light step has
// two kinds of points. The shape points follow the cable from the plug to the far end. The white dots pin their LED to
// a place on that line. Each point lands in the room where its ray meets a block, a wall or the floor.

import type { Vec3 } from "../../../../core/stage.ts";
import type { Seen } from "./api.ts";
import { cast } from "./scene.ts";
import { seg } from "../../../../components/seg/seg.ts";
import { alert } from "../../../../components/alert/alert.ts";
import { element } from "../../../../core/dom.ts";
import { t } from "../../../../core/i18n.ts";

type Px = [number, number];
export type Step = "photo" | "room" | "light";
export type Mode = "shape" | "marks";

/** A white dot on the photo, and the LED that shows it. */
export interface Ref {
  led: number;
  px: Px;
}

/** The joints of the light in the room, and the place of each one along it: 0 at the plug, 1 at the far end. */
export interface Traced {
  path: Vec3[];
  along: number[];
}

function button(text: string, run: () => void, primary = false): HTMLButtonElement {
  const b = element("button", primary ? "button primary" : "button", text);
  b.type = "button";
  b.addEventListener("click", run);
  return b;
}

/** The LEDs that show white between the two ends. */
export function marksOf(leds: number, every: number): number[] {
  const out: number[] = [];
  if (every > 0) for (let k = every; k < leds - 1; k += every) out.push(k);
  return out;
}

const lerp = (a: Vec3, b: Vec3, f: number): Vec3 => [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
const dist = (a: Vec3, b: Vec3): number => Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);

/** The place on the line `line` nearest to `p`: the index of the part and the fraction along it. */
function nearest(line: Px[], p: Px): { k: number; f: number } {
  let best = { k: 0, f: 0, d: Number.POSITIVE_INFINITY };
  for (let k = 0; k + 1 < line.length; k += 1) {
    const [a, b] = [line[k] ?? p, line[k + 1] ?? p];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const n = dx * dx + dy * dy;
    const f = n > 0 ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / n)) : 0;
    const d = Math.hypot(a[0] + dx * f - p[0], a[1] + dy * f - p[1]);
    if (d < best.d) best = { k, f, d };
  }
  return { k: best.k, f: best.f };
}

/** Gives each joint with no place the place that its distance gives it between the two places around it. */
function fill(points: Vec3[], known: (number | null)[]): number[] {
  const out = known.map((v) => v ?? Number.NaN);
  let last = 0;
  for (let next = 1; next < out.length; next += 1) {
    if (Number.isNaN(out[next] ?? Number.NaN)) continue;
    let total = 0;
    for (let k = last; k < next; k += 1) total += dist(points[k] ?? [0, 0, 0], points[k + 1] ?? [0, 0, 0]);
    let run = 0;
    for (let k = last + 1; k < next; k += 1) {
      run += dist(points[k - 1] ?? [0, 0, 0], points[k] ?? [0, 0, 0]);
      const [a, b] = [out[last] ?? 0, out[next] ?? 0];
      out[k] = total > 0 ? a + ((b - a) * run) / total : a;
    }
    last = next;
  }
  // A white dot clicked out of order must not turn the light back.
  let top = 0;
  return out.map((v) => (top = Math.max(top, Number.isNaN(v) ? top : v)));
}

export class Steps {
  step: Step = "photo";
  mode: Mode = "shape";
  /** The shape points, from the plug to the far end. */
  readonly taps: Px[] = [];
  /** The white dots placed so far, in the order of their LEDs. */
  readonly refs: Ref[] = [];
  /** The switch of the steps, shown once the photo is in. */
  readonly switch: HTMLElement;
  /** The line of the light step: what to click next, with the buttons of the points. */
  readonly row = element("div", "trace-head");
  private readonly tools: HTMLElement[];
  /** The light takes white dots: a neon rope takes the shape alone. */
  private readonly dots: boolean;
  private readonly set: (step: Step) => void;
  private readonly changed: () => void;
  /** The LEDs of the white dots, once the light shows them. */
  private marks: number[] = [];
  private count = 0;

  constructor(changed: () => void, dots: boolean) {
    this.changed = changed;
    this.dots = dots;
    const picker = seg({
      label: t("stage.trace.steps"),
      choices: [
        { value: "photo", label: t("stage.trace.step.photo") },
        { value: "room", label: t("stage.trace.step.room") },
        { value: "light", label: t("stage.trace.step.light") },
      ],
      value: "photo",
      change: (v) => {
        this.go(v);
      },
    });
    this.switch = picker.node;
    this.set = (v) => {
      picker.set(v);
    };
    const mode = seg({
      label: t("stage.trace.mode"),
      choices: [
        { value: "shape", label: t("stage.trace.mode.shape") },
        { value: "marks", label: t("stage.trace.mode.marks") },
      ],
      value: "shape",
      change: (v) => {
        this.mode = v;
        changed();
      },
    });
    const undo = button(t("stage.trace.undo"), () => {
      (this.mode === "shape" ? this.taps : this.refs).pop();
      changed();
    });
    const clear = button(t("stage.trace.clear"), () => {
      (this.mode === "shape" ? this.taps : this.refs).length = 0;
      changed();
    });
    this.tools = dots ? [mode.node, undo, clear] : [undo, clear];
  }

  /** The white dots that the light shows: `leds` hues, a white one every `every`. A change clears the placed dots. */
  lit(leds: number, every: number): void {
    const marks = marksOf(leds, every);
    if (leds === this.count && marks.join() === this.marks.join()) return;
    this.marks = marks;
    this.count = leds;
    this.refs.length = 0;
  }

  clear(): void {
    this.taps.length = 0;
    this.refs.length = 0;
  }

  go(step: Step): void {
    this.step = step;
    this.set(step);
    this.changed();
  }

  /** The light can be saved: the shape has two points or more. A light that did not turn on gives the shape alone. */
  done(): boolean {
    return this.taps.length > 1;
  }

  /** A click off the line adds a shape point. A white dot goes on the line alone. */
  tap(px: Px): void {
    if (this.mode !== "shape") return;
    this.taps.push(px);
    this.changed();
  }

  /** A click on the line between two shape points: a bend there, or the next white dot. */
  insert(index: number, px: Px): void {
    if (this.mode === "marks") {
      const led = this.marks[this.refs.length];
      if (led === undefined) return;
      this.refs.push({ led, px: this.onLine(px) });
      this.order();
    } else this.taps.splice(index, 0, px);
    this.changed();
  }

  /** Numbers the white dots from the plug: a dot placed before another one takes its LED, and the next ones move on. */
  private order(): void {
    const at = (ref: Ref): number => {
      const { k, f } = nearest(this.taps, ref.px);
      return k + f;
    };
    const sorted = [...this.refs];
    sorted.sort((a, b) => at(a) - at(b));
    this.refs.splice(0, this.refs.length, ...sorted);
    this.refs.forEach((ref, i) => {
      ref.led = this.marks[i] ?? ref.led;
    });
  }

  /** The place on the shape nearest to `px`. */
  private onLine(px: Px): Px {
    if (this.taps.length < 2) return px;
    const { k, f } = nearest(this.taps, px);
    const [a, b] = [this.taps[k] ?? px, this.taps[k + 1] ?? px];
    return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
  }

  move(index: number, px: Px): void {
    if (index < 0 || index >= this.taps.length) return;
    this.taps[index] = px;
    this.changed();
  }

  moveRef(index: number, px: Px): void {
    const ref = this.refs[index];
    if (!ref) return;
    ref.px = this.onLine(px);
    this.order();
    this.changed();
  }

  /** The shape in the room, with each white dot as a joint on it. A point that meets nothing drops out. */
  traced(seen: Seen, size: Px): Traced {
    const hits = this.taps.flatMap((px) => {
      const p = cast(seen, size, px);
      return p ? [{ px, p }] : [];
    });
    if (hits.length < 2) return { path: [], along: [] };
    const line = hits.map((h) => h.px);
    const last = Math.max(1, this.count - 1);
    const joints = hits.map((h, k) => ({ at: k, p: h.p, along: k === 0 ? 0 : k === hits.length - 1 ? 1 : (null as number | null) }));
    for (const ref of this.refs) {
      const { k, f } = nearest(line, ref.px);
      const [a, b] = [hits[k], hits[k + 1]];
      if (!a || !b) continue;
      const on: Px = [a.px[0] + (b.px[0] - a.px[0]) * f, a.px[1] + (b.px[1] - a.px[1]) * f];
      joints.push({ at: k + Math.min(Math.max(f, 1e-6), 1 - 1e-6), p: cast(seen, size, on) ?? lerp(a.p, b.p, f), along: ref.led / last });
    }
    joints.sort((x, y) => x.at - y.at);
    const along = fill(joints.map((j) => j.p), joints.map((j) => j.along));
    return { path: joints.map((j) => j.p), along: along.map((v) => Math.round(v * 1e4) / 1e4) };
  }

  /** Shows the step: the room step shows the corner line, the light step this row. */
  show(fitRow: HTMLElement): void {
    this.row.hidden = this.step !== "light";
    fitRow.hidden = this.step !== "room";
    this.row.replaceChildren(alert({ tone: "info", title: this.next(), body: t(this.dots ? "stage.trace.taps.help" : "stage.trace.taps.help.shape"), actions: this.tools }));
  }

  /** What to click next. */
  private next(): string {
    const k = this.refs.length;
    const total = this.marks.length;
    if (this.mode === "shape") return t(this.taps.length === 0 ? "stage.trace.taps.start" : "stage.trace.taps.along");
    if (total === 0) return t("stage.trace.taps.nomarks");
    if (this.taps.length < 2) return t("stage.trace.taps.shapefirst");
    if (k < total) return t("stage.trace.taps.mark", { n: String(k + 1), total: String(total), led: String(this.marks[k] ?? 0) });
    return t("stage.trace.taps.done");
  }
}
