// The photo under the room. The lines are the edges of the room and of the blocks, as the pose sees them. In the room
// step, a drag of a corner pins it where it is on the photo, and a double click lets it go. In the light step, a click
// adds a shape point or the next white dot, and a click on a line adds a bend.

import type { Vec3 } from "../../../../core/stage.ts";
import type { Seen } from "./api.ts";
import type { Photo } from "./photo.ts";
import type { Ref } from "./steps.ts";
import { project, projectEdge } from "./scene.ts";
import { element } from "../../../../core/dom.ts";
import { CLICK, zoomable } from "./zoom.ts";

const SVG = "http://www.w3.org/2000/svg";
/** How far a corner can sit outside the photo, as a part of its width or height. A corner out of the frame of the camera
 * still pins the pose. */
const REACH = 0.5;
/** A corner closer than this to a shown one, in radii of a handle, stays hidden until the zoom pulls them apart. */
const GAP = 3;

type Px = [number, number];

/** The hue that the server paints at `t`: red at the controller, magenta at the far end. */
const hueAt = (t: number): string => `hsl(${String(Math.round(300 * t))} 100% 50%)`;

export interface View {
  seen: Seen;
  corners: Vec3[];
  edges: [Vec3, Vec3][];
  /** The pinned corners: index in `corners`, place on the photo. */
  pins: Map<number, Px>;
  /** The step: `room` moves the corners, `light` takes the clicks along the light. */
  step: "room" | "light";
  /** The light step places the white dots: the line of the light fades under them. */
  marks: boolean;
  /** The points of the light that the user clicked, from the plug. */
  taps: Px[];
  /** The white dots that the user placed. */
  refs: Ref[];
}

interface Hands {
  pin: (corner: number, px: Px) => void;
  unpin: (corner: number) => void;
  /** A click on the photo: a point at the end of the light. */
  tap: (px: Px) => void;
  /** A point of the light dragged to a new place. */
  move: (index: number, px: Px) => void;
  /** A white dot dragged to a new place. */
  moveRef: (index: number, px: Px) => void;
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

/** A shape point or a white dot under the pointer: its kind and its index. */
function pointOf(target: EventTarget | null): { kind: "tap" | "ref"; corner: number } | null {
  if (!(target instanceof SVGCircleElement)) return null;
  const { tap, ref } = target.dataset;
  if (tap !== undefined) return { kind: "tap", corner: Number(tap) };
  return ref === undefined ? null : { kind: "ref", corner: Number(ref) };
}

/** The place of the pointer on the photo, in pixels of the photo. `reach` is the part of the photo that a point can
 * sit outside it. */
function pixelAt(svg: SVGSVGElement, photo: Photo, event: PointerEvent, reach = 0): Px {
  const box = svg.getBoundingClientRect();
  const x = ((event.clientX - box.left) / box.width) * photo.width;
  const y = ((event.clientY - box.top) / box.height) * photo.height;
  const [w, h] = [photo.width * reach, photo.height * reach];
  return [Math.max(-w, Math.min(photo.width + w, x)), Math.max(-h, Math.min(photo.height + h, y))];
}

/** A drag of a corner moves it on the screen, and the release pins it. A double click on a pin lets it go. In the light
 * step, a click adds a point and a drag of a point moves it. A drag elsewhere moves the view and adds nothing. */
function grab(svg: SVGSVGElement, photo: Photo, hands: Hands): void {
  const { pin, unpin, tap, move, moveRef, insert } = hands;
  const at = (event: PointerEvent, reach = 0): Px => pixelAt(svg, photo, event, reach);
  /** `corner` is the index of the corner, of the point of the light, or of the white dot, as `kind` says. */
  let held: { corner: number; circle: SVGCircleElement; id: number; kind: "corner" | "tap" | "ref" } | null = null;
  /** A press on the photo or on a line, which adds a point if it ends as a click. */
  let press: { id: number; from: Px; gap: number | null } | null = null;
  svg.addEventListener("pointerdown", (event) => {
    // The right and the middle buttons move the zoomed view.
    if (event.button !== 0) return;
    const target = event.target;
    const point = svg.dataset.step === "light" ? pointOf(target) : null;
    const corner = target instanceof SVGCircleElement && target.dataset.corner !== undefined;
    if (target instanceof SVGCircleElement && (point || corner)) {
      event.preventDefault();
      event.stopPropagation();
      svg.setPointerCapture(event.pointerId);
      held = { ...(point ?? { kind: "corner", corner: Number(target.dataset.corner) }), circle: target, id: event.pointerId };
    } else if (svg.dataset.step === "light") {
      const gap = target instanceof SVGLineElement && target.dataset.gap !== undefined ? Number(target.dataset.gap) : null;
      press = { id: event.pointerId, from: [event.clientX, event.clientY], gap };
    }
  });
  svg.addEventListener("pointermove", (event) => {
    if (!held || event.pointerId !== held.id) return;
    const [x, y] = at(event, held.kind === "corner" ? REACH : 0);
    held.circle.setAttribute("cx", String(x));
    held.circle.setAttribute("cy", String(y));
  });
  const release = (event: PointerEvent): void => {
    if (press?.id === event.pointerId) {
      const { from, gap } = press;
      press = null;
      const click = event.type === "pointerup" && Math.hypot(event.clientX - from[0], event.clientY - from[1]) < CLICK;
      if (click && gap === null) tap(at(event));
      else if (click && gap !== null) insert(gap, at(event));
    }
    if (!held || event.pointerId !== held.id) return;
    const { corner, kind } = held;
    held = null;
    if (kind === "tap") move(corner, at(event));
    else if (kind === "ref") moveRef(corner, at(event));
    else pin(corner, at(event, REACH));
  };
  svg.addEventListener("pointerup", release);
  svg.addEventListener("pointercancel", release);
  svg.addEventListener("dblclick", (event) => {
    if (event.target instanceof SVGCircleElement && event.target.dataset.pinned !== undefined) unpin(Number(event.target.dataset.corner));
  });
}

/** The shape points, joined in the rainbow of the light, with a white dot at the plug. A wide clear line under each part
 * takes the clicks that add a point there. */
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
    const dot = shape("circle", { cx: x, cy: y, r: unit * (i === 0 ? 1.6 : 1.1), class: i === 0 ? "trace-tap-start" : "trace-tap" });
    dot.dataset.tap = String(i);
    return dot;
  });
  return [...parts, ...dots];
}

/** The white dots that the user placed, each with the number of its LED. */
function references(refs: Ref[], unit: number): SVGElement[] {
  return refs.flatMap(({ led, px: [x, y] }, i) => {
    const ring = shape("circle", { cx: x, cy: y, r: unit * 1.4, class: "trace-ref" });
    ring.dataset.ref = String(i);
    const label = shape("text", { x: x + unit * 2, y: y - unit * 1.4, "font-size": unit * 3, class: "trace-tap-label" });
    label.textContent = String(led);
    return [ring, label];
  });
}

/** The handles of the corners in reach. The pins come first, then the corners of the room, then those of the blocks. */
function corners(view: View, size: Px, unit: number): SVGElement[] {
  const [w, h] = [size[0] * REACH, size[1] * REACH];
  const all = view.corners.map((_, i) => i);
  const order = [...all.filter((i) => view.pins.has(i)), ...all.filter((i) => !view.pins.has(i))];
  const shown: Px[] = [];
  return order.flatMap((i) => {
    const pinned = view.pins.get(i);
    const c = view.corners[i];
    const p = pinned ?? (c ? project(view.seen, size, c) : null);
    if (!p || p[0] < -w || p[1] < -h || p[0] > size[0] + w || p[1] > size[1] + h) return [];
    if (!pinned && shown.some((q) => Math.hypot(q[0] - p[0], q[1] - p[1]) < unit * 1.6 * GAP)) return [];
    shown.push(p);
    const circle = shape("circle", { cx: p[0], cy: p[1], r: unit * 1.6, class: pinned ? "trace-pin" : "trace-corner" });
    circle.dataset.corner = String(i);
    if (pinned) circle.dataset.pinned = "";
    return [circle];
  });
}

/** `hands` takes the drags of the corners and the clicks along the light. */
export function pane(photo: Photo, label: string, hands: Hands): Pane {
  const node = element("figure", "trace-photo");
  const img = element("img", "");
  img.src = photo.url;
  // A drag on the photo moves the view: the browser must not drag the image out.
  img.draggable = false;
  img.alt = label;
  const svg = shape("svg", { viewBox: `0 0 ${String(photo.width)} ${String(photo.height)}`, preserveAspectRatio: "none" });
  const frame = element("div", "trace-frame");
  frame.append(img, svg);
  const size: Px = [photo.width, photo.height];
  // A radius in pixels of the photo that gives one size on the screen whatever the size of the photo and the zoom.
  const base = Math.max(photo.width, photo.height) / 200;
  let unit = base;
  let last: View | null = null;
  node.append(
    zoomable(frame, (scale) => {
      unit = base / scale;
      if (last) show(last);
    }),
  );
  grab(svg, photo, hands);
  const show = (view: View): void => {
    last = view;
    const lines = view.edges.flatMap(([a, b]) => {
      const seg = projectEdge(view.seen, size, a, b);
      return seg ? [shape("line", { x1: seg[0][0], y1: seg[0][1], x2: seg[1][0], y2: seg[1][1], class: "trace-edge" })] : [];
    });
    svg.dataset.step = view.step;
    svg.toggleAttribute("data-marks", view.marks);
    const handles = view.step === "light" ? [] : corners(view, size, unit);
    // From each pin to the place of its corner in the fit: a long line shows a corner that does not fit.
    const misses = view.step === "light" ? [] : [...view.pins].flatMap(([i, px]) => {
      const c = view.corners[i];
      const p = c ? project(view.seen, size, c) : null;
      return p ? [shape("line", { x1: px[0], y1: px[1], x2: p[0], y2: p[1], class: "trace-miss" })] : [];
    });
    svg.replaceChildren(...lines, ...misses, ...handles, ...trail(view.taps, unit), ...references(view.refs, unit));
  };
  return { node, show };
}
