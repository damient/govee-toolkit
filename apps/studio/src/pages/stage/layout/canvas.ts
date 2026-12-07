import { fit as fitView } from "./iso.ts";
import { element } from "../../../core/dom.ts";
import { type Paint, paint } from "./paint.ts";
import { type Layers, render } from "./render.ts";
import { state } from "./model.ts";

export interface Canvas {
  canvas: HTMLCanvasElement;
  /** Draw at the next frame. More calls before it draw once. */
  draw: () => void;
  fit: () => void;
  rotate: (step: number) => void;
}

/** The iso view of the room. `layers` adds the preview: its colors and the light they throw. */
export function isoCanvas(host: HTMLElement, signal: AbortSignal, layers?: (ctx: CanvasRenderingContext2D) => Layers): Canvas {
  const canvas = element("canvas", "stage-canvas");
  host.append(canvas);
  const context = canvas.getContext("2d");
  let frame = 0;
  let fitted = false;
  // A probe reads the tokens of the theme: read them again only after a change of theme.
  let colors: Paint | null = null;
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
    colors ??= paint(host);
    render(context, w, h, colors, layers?.(context));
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
  onTheme(() => {
    colors = null;
    draw();
  }, signal);
  signal.addEventListener("abort", () => {
    observer.disconnect();
    cancelAnimationFrame(frame);
  });
  return { canvas, draw, fit, rotate };
}

/** Call `run` after a change of the theme, in Studio or in the system. */
function onTheme(run: () => void, signal: AbortSignal): void {
  const themes = new MutationObserver(run);
  themes.observe(document.documentElement, { attributeFilter: ["data-theme"] });
  matchMedia("(prefers-color-scheme: light)").addEventListener("change", run, { signal });
  signal.addEventListener("abort", () => {
    themes.disconnect();
  });
}
