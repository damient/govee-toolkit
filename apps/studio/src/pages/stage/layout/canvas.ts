import { fit as fitView } from "./iso.ts";
import { element } from "../../../core/dom.ts";
import { onTheme } from "../../../core/theme.ts";
import { type Paint, paint } from "./paint.ts";
import { render } from "./render.ts";
import { type Look, state } from "./model.ts";
import { lookOf, turnLook, viewPicker } from "./views.ts";
import { type Glow, space } from "./space/space.ts";
import { steer } from "./steer.ts";

export interface Canvas {
  canvas: HTMLCanvasElement;
  /** Draw at the next frame. More calls before it draw once. */
  draw: () => void;
  fit: () => void;
  rotate: (step: number) => void;
}

function resize(canvas: HTMLCanvasElement, w: number, h: number, dpr: number): void {
  if (canvas.width === Math.round(w * dpr) && canvas.height === Math.round(h * dpr)) return;
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
}

/** The overlay of the iso view and of a side view takes the pointer. In a camera view, a drag turns the camera: `steer.ts`. */
function show(look: Look, overlay: HTMLCanvasElement, scene: HTMLCanvasElement): void {
  const camera = look.startsWith("camera:");
  overlay.style.display = camera ? "none" : "";
  scene.style.cursor = camera ? "grab" : "";
}

/** A turn of a side view gives the next side. Any other turn turns the iso view. */
function turn(step: number): void {
  if (turnLook(step)) return;
  state.look = "iso";
  state.view.rot = (state.view.rot + step + 4) % 4;
}

/** Draws again after a resize, and after a change of theme, which `theme` hears first. `end` runs at the abort. */
function watch(canvases: HTMLCanvasElement[], draw: () => void, signal: AbortSignal, on: { theme: () => void; end: () => void }): void {
  const observer = new ResizeObserver(draw);
  for (const c of canvases) observer.observe(c);
  onTheme(() => {
    on.theme();
    draw();
  }, signal);
  signal.addEventListener("abort", () => {
    observer.disconnect();
    on.end();
  });
}

/** Fit the iso view to the room, and take the zoom and the pan off a side view. */
function refit(look: Look, w: number, h: number): void {
  if (look === "iso") {
    // The fit projects through the iso view: the lens of the last side view must go first.
    state.view.lens = null;
    fitView(state.view, state.size, w, h);
  }
  state.view.side = { k: 1, dx: 0, dy: 0 };
}

/** The room in 3D: the iso view, with the overlay that edits it, or a side, or a camera. `glow` gives the pixels of the lit view. */
export function isoCanvas(host: HTMLElement, signal: AbortSignal, glow?: () => Glow): Canvas {
  const deep = space(host, glow);
  steer(deep.canvas, signal);
  const canvas = element("canvas", "stage-canvas stage-overlay");
  host.append(canvas);
  const context = canvas.getContext("2d");
  let frame = 0;
  let fitted = false;
  // A probe reads the tokens of the theme: read them again only after a change of theme.
  let colors: Paint | null = null;
  const paintNow = (): void => {
    frame = 0;
    if (!context || !canvas.isConnected) return;
    const look = lookOf();
    const dpr = devicePixelRatio || 1;
    show(look, canvas, deep.canvas);
    const { clientWidth: w, clientHeight: h } = deep.canvas;
    if (w === 0 || h === 0) return;
    colors ??= paint(host);
    views.sync();
    if (!fitted) refit(look, w, h);
    fitted = true;
    deep.render(look, w, h, colors);
    if (look.startsWith("camera:")) return;
    resize(canvas, w, h, dpr);
    context.setTransform(dpr, 0, 0, dpr, 0, 0);
    render(context, w, h, colors, deep.pick);
  };
  const draw = (): void => void (frame ||= requestAnimationFrame(paintNow));
  const fit = (): void => {
    fitted = false;
    draw();
  };
  const views = viewPicker(fit);
  host.append(views.node);
  const rotate = (step: number): void => {
    turn(step);
    fit();
  };
  watch([canvas, deep.canvas], draw, signal, {
    theme: () => {
      colors = null;
    },
    end: () => {
      cancelAnimationFrame(frame);
      deep.dispose();
    },
  });
  return { canvas, draw, fit, rotate };
}
