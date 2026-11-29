import { fit as fitView } from "./iso.ts";
import { element } from "../../../core/dom.ts";
import { paint } from "./paint.ts";
import { render } from "./render.ts";
import { state } from "./model.ts";

export interface Canvas {
  canvas: HTMLCanvasElement;
  /** Draw at the next frame. More calls before it draw once. */
  draw: () => void;
  fit: () => void;
  rotate: (step: number) => void;
}

/** The iso view of the room. `overlay` draws over the room: the preview colors. */
export function isoCanvas(
  host: HTMLElement,
  signal: AbortSignal,
  overlay?: (ctx: CanvasRenderingContext2D) => void,
): Canvas {
  const canvas = element("canvas", "stage-canvas");
  host.append(canvas);
  const context = canvas.getContext("2d");
  let frame = 0;
  let fitted = false;
  const paintNow = (): void => {
    frame = 0;
    if (!context || !canvas.isConnected) return;
    const dpr = devicePixelRatio || 1;
    const { clientWidth: w, clientHeight: h } = canvas;
    if (w === 0 || h === 0) return;
    if (!fitted) {
      fitView(state.view, state.size, w, h);
      fitted = true;
    }
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    context.setTransform(dpr, 0, 0, dpr, 0, 0);
    render(context, w, h, paint(host), overlay && (() => {
      overlay(context);
    }));
  };
  const draw = (): void => {
    frame ||= requestAnimationFrame(paintNow);
  };
  const fit = (): void => {
    fitted = false;
    draw();
  };
  const rotate = (step: number): void => {
    state.view.rot = (state.view.rot + step + 4) % 4;
    fit();
  };
  const observer = new ResizeObserver(draw);
  observer.observe(canvas);
  signal.addEventListener("abort", () => {
    observer.disconnect();
    cancelAnimationFrame(frame);
  });
  return { canvas, draw, fit, rotate };
}
