// The photo under the room. The lines are the edges of the room and of the blocks, as the pose sees them. In the room
// step, a drag of a corner pins it where it is on the photo, and a double click lets it go. In the light step, a click
// adds a point of the light. The small dots are the LEDs that the server found.

import type { Vec3 } from "../../../../core/stage.ts";
import type { Mark, Seen } from "./api.ts";
import type { Photo } from "./photo.ts";
import { project, projectEdge } from "./scene.ts";
import { element } from "../../../../core/dom.ts";

const SVG = "http://www.w3.org/2000/svg";

type Px = [number, number];

/** The hue that the server paints at `t`: red at the controller, magenta at the far end. */
const hueAt = (t: number): string => `hsl(${String(Math.round(300 * t))} 100% 50%)`;

export interface View {
  seen: Seen;
  corners: Vec3[];
  edges: [Vec3, Vec3][];
  /** The pinned corners: index in `corners`, place on the photo. */
  pins: Map<number, Px>;
  leds: Mark[];
  /** The step: `room` moves the corners, `light` takes the clicks along the light. */
  step: "room" | "light";
  /** The points of the light that the user clicked, from the plug. */
  taps: Px[];
}

interface Hands {
  pin: (corner: number, px: Px) => void;
  unpin: (corner: number) => void;
  /** A click on the photo: a point at the end of the light. */
  tap: (px: Px) => void;
  /** A point of the light dragged to a new place. */
  move: (index: number, px: Px) => void;
  /** A click on the line between point `index - 1` and point `index`. */
  insert: (index: number, px: Px) => void;
}

export interface Pane {
  node: HTMLElement;
  show: (view: View) => void;
}

function shape<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>): SVGElementTagNameMap[K] {
  const node = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  return node;
}

/** A drag of a corner moves it on the screen, and the release pins it. A double click on a pin lets it go. */
function grab(svg: SVGSVGElement, photo: Photo, hands: Hands): void {
  const { pin, unpin, tap, move, insert } = hands;
  const at = (event: PointerEvent): Px => {
    const box = svg.getBoundingClientRect();
    const x = ((event.clientX - box.left) / box.width) * photo.width;
    const y = ((event.clientY - box.top) / box.height) * photo.height;
    return [Math.max(0, Math.min(photo.width, x)), Math.max(0, Math.min(photo.height, y))];
  };
  /** `corner` is the index of the corner, or of the point of the light when `tap` is true. */
  let held: { corner: number; circle: SVGCircleElement; id: number; tap?: true } | null = null;
  svg.addEventListener("pointerdown", (event) => {
    const target = event.target;
    if (svg.dataset.step === "light") {
      if (event.button !== 0) return;
      if (target instanceof SVGCircleElement && target.dataset.tap !== undefined) {
        event.preventDefault();
        svg.setPointerCapture(event.pointerId);
        held = { corner: Number(target.dataset.tap), circle: target, id: event.pointerId, tap: true };
      } else if (target instanceof SVGLineElement && target.dataset.gap !== undefined) insert(Number(target.dataset.gap), at(event));
      else tap(at(event));
      return;
    }
    if (!(target instanceof SVGCircleElement) || target.dataset.corner === undefined) return;
    event.preventDefault();
    svg.setPointerCapture(event.pointerId);
    held = { corner: Number(target.dataset.corner), circle: target, id: event.pointerId };
  });
  svg.addEventListener("pointermove", (event) => {
    if (!held || event.pointerId !== held.id) return;
    const [x, y] = at(event);
    held.circle.setAttribute("cx", String(x));
    held.circle.setAttribute("cy", String(y));
  });
  const release = (event: PointerEvent): void => {
    if (!held || event.pointerId !== held.id) return;
    const { corner, tap: point } = held;
    held = null;
    if (point) move(corner, at(event));
    else pin(corner, at(event));
  };
  svg.addEventListener("pointerup", release);
  svg.addEventListener("pointercancel", release);
  svg.addEventListener("dblclick", (event) => {
    const target = event.target;
    if (target instanceof SVGCircleElement && target.dataset.pinned !== undefined) unpin(Number(target.dataset.corner));
  });
}

/** The line of the clicks, in the rainbow of the light, with a white dot at the plug. A wide clear line under each
 * part takes the clicks that add a point there. */
function trail(taps: Px[], unit: number): SVGElement[] {
  const n = taps.length;
  const parts = taps.slice(1).flatMap((q, i) => {
    const p = taps[i] ?? q;
    const ends = { x1: p[0], y1: p[1], x2: q[0], y2: q[1] };
    const hit = shape("line", { ...ends, class: "trace-tap-hit" });
    hit.dataset.gap = String(i + 1);
    return [shape("line", { ...ends, stroke: hueAt((i + 0.5) / Math.max(1, n - 1)), class: "trace-tap-line" }), hit];
  });
  const dots = taps.map(([x, y], i) => {
    const dot = shape("circle", { cx: x, cy: y, r: unit * (i === 0 ? 1.6 : 1.2), class: i === 0 ? "trace-tap-start" : "trace-tap" });
    dot.dataset.tap = String(i);
    return dot;
  });
  return [...parts, ...dots];
}

/** `hands` takes the drags of the corners and the clicks along the light. */
export function pane(photo: Photo, label: string, hands: Hands): Pane {
  const node = element("figure", "trace-photo");
  const img = element("img", "");
  img.src = photo.url;
  img.alt = label;
  const svg = shape("svg", { viewBox: `0 0 ${String(photo.width)} ${String(photo.height)}`, preserveAspectRatio: "none" });
  const frame = element("div", "trace-frame");
  frame.append(img, svg);
  node.append(frame);
  const size: Px = [photo.width, photo.height];
  // A radius in pixels of the photo that gives one size on the screen whatever the scale.
  const unit = Math.max(photo.width, photo.height) / 200;
  grab(svg, photo, hands);
  const show = (view: View): void => {
    const lines = view.edges.flatMap(([a, b]) => {
      const seg = projectEdge(view.seen, size, a, b);
      return seg ? [shape("line", { x1: seg[0][0], y1: seg[0][1], x2: seg[1][0], y2: seg[1][1], class: "trace-edge" })] : [];
    });
    const leds = view.leds.map(([x, y, t]) => shape("circle", { cx: x, cy: y, r: unit * 0.6, fill: hueAt(t), class: "trace-led" }));
    svg.dataset.step = view.step;
    const handles = view.step === "light" ? [] : view.corners.flatMap((c, i) => {
      const pinned = view.pins.get(i);
      const p = pinned ?? project(view.seen, size, c);
      if (!p || p[0] < 0 || p[1] < 0 || p[0] > size[0] || p[1] > size[1]) return [];
      const circle = shape("circle", { cx: p[0], cy: p[1], r: unit * 1.6, class: pinned ? "trace-pin" : "trace-corner" });
      circle.dataset.corner = String(i);
      if (pinned) circle.dataset.pinned = "";
      return [circle];
    });
    // From each pin to the place of its corner in the fit: a long line shows a corner that does not fit.
    const misses = view.step === "light" ? [] : [...view.pins].flatMap(([i, px]) => {
      const c = view.corners[i];
      const p = c ? project(view.seen, size, c) : null;
      return p ? [shape("line", { x1: px[0], y1: px[1], x2: p[0], y2: p[1], class: "trace-miss" })] : [];
    });
    svg.replaceChildren(...lines, ...leds, ...misses, ...handles, ...trail(view.taps, unit));
  };
  return { node, show };
}
