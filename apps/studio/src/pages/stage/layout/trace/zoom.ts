// The zoom of the photo: the wheel zooms about the pointer, and a drag moves the view. A drag with the left button
// starts after a move of `CLICK` pixels, so that a click stays a click. The photo keeps its place in the page: the frame
// scales inside a box that clips it. The view can go past the edges of the photo, where a corner of the room can sit.

import { element } from "../../../../core/dom.ts";

/** A press and its release closer than this, in screen pixels, make a click. A longer move drags the view. */
export const CLICK = 5;

const MAX = 8;
const MIN = 0.4;
/** The part of the box that the photo keeps in view, on each axis. */
const KEEP = 0.25;
/** The zoom change for one pixel of wheel travel. */
const RATE = 0.0015;

/** The scale and the offset of the frame in its box, in screen pixels. */
interface View {
  frame: HTMLElement;
  k: number;
  x: number;
  y: number;
  apply: () => void;
}

function wheel(box: HTMLElement, view: View): void {
  box.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      const r = box.getBoundingClientRect();
      // The offset of the frame is from its place in the box: the frame is centered.
      const [px, py] = [event.clientX - r.left - view.frame.offsetLeft, event.clientY - r.top - view.frame.offsetTop];
      const next = Math.min(MAX, Math.max(MIN, view.k * Math.exp(-event.deltaY * RATE)));
      view.x = px - ((px - view.x) * next) / view.k;
      view.y = py - ((py - view.y) * next) / view.k;
      view.k = next;
      view.apply();
    },
    { passive: false },
  );
}

/** A point or a corner takes its press before it reaches the box, so a drag here moves the view. */
function drag(box: HTMLElement, view: View): void {
  let held: { id: number; from: [number, number]; at: [number, number]; moving: boolean } | null = null;
  box.addEventListener("pointerdown", (event) => {
    if (event.button > 2) return;
    const left = event.button === 0;
    if (!left) {
      event.preventDefault();
      box.setPointerCapture(event.pointerId);
    }
    held = { id: event.pointerId, from: [event.clientX, event.clientY], at: [view.x, view.y], moving: !left };
  });
  box.addEventListener("pointermove", (event) => {
    if (held?.id !== event.pointerId) return;
    if (!held.moving) {
      if (Math.hypot(event.clientX - held.from[0], event.clientY - held.from[1]) < CLICK) return;
      held.moving = true;
      box.setPointerCapture(event.pointerId);
    }
    view.x = held.at[0] + event.clientX - held.from[0];
    view.y = held.at[1] + event.clientY - held.from[1];
    view.apply();
  });
  const release = (event: PointerEvent): void => {
    if (held?.id === event.pointerId) held = null;
  };
  box.addEventListener("pointerup", release);
  box.addEventListener("pointercancel", release);
  box.addEventListener("contextmenu", (event) => {
    event.preventDefault();
  });
}

/** Wraps `frame` in a box that zooms it. `zoomed` gets the scale after each change. */
export function zoomable(frame: HTMLElement, zoomed: (scale: number) => void): HTMLElement {
  const box = element("div", "trace-zoom");
  box.append(frame);
  frame.style.transformOrigin = "0 0";
  const view: View = {
    frame,
    k: 1,
    x: 0,
    y: 0,
    apply: () => {
      // The photo keeps a part of the box on each axis, so that the user does not lose it.
      const [left, top] = [frame.offsetLeft, frame.offsetTop];
      const [w, h] = [box.clientWidth, box.clientHeight];
      view.x = Math.min(w * (1 - KEEP) - left, Math.max(w * KEEP - left - frame.offsetWidth * view.k, view.x));
      view.y = Math.min(h * (1 - KEEP) - top, Math.max(h * KEEP - top - frame.offsetHeight * view.k, view.y));
      frame.style.transform = `translate(${String(view.x)}px, ${String(view.y)}px) scale(${String(view.k)})`;
      zoomed(view.k);
    },
  };
  wheel(box, view);
  drag(box, view);
  return box;
}
