// The bar between the view and the timeline: a drag sets the height of the
// timeline, and a double click gives back the default height.

import { pointerDrag } from "./drag.ts";
import { clamp } from "../../../core/math.ts";
import { readText, writeLocal } from "../../../core/prefs.ts";
import { element } from "../../../core/dom.ts";

const KEY = "stage.timeline";
/** The view and the timeline each keep at least this height, in pixels. */
const MIN_PX = 160;

function apply(root: HTMLElement, px: number | null): void {
  if (px === null) root.style.removeProperty("--tl-height");
  else root.style.setProperty("--tl-height", `${px}px`);
}

/** The bar, for the grid area `split` of `root`. `resized` follows each change of the height. */
export function split(root: HTMLElement, resized: () => void, signal: AbortSignal): HTMLElement {
  const bar = element("div", "stage-split");
  bar.setAttribute("role", "separator");
  bar.setAttribute("aria-orientation", "horizontal");
  const stored = Number(readText(KEY));
  if (Number.isFinite(stored) && stored >= MIN_PX) apply(root, stored);
  bar.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    document.body.classList.add("stage-splitting");
    const box = root.getBoundingClientRect();
    let px = 0;
    pointerDrag(bar, event, {
      threshold: 0,
      axis: "y",
      move: (next) => {
        px = Math.round(clamp(box.bottom - next.clientY, [MIN_PX, box.height - MIN_PX]));
        apply(root, px);
        resized();
      },
      end: () => {
        document.body.classList.remove("stage-splitting");
        if (px > 0) writeLocal(KEY, String(px));
      },
    });
  }, { signal });
  bar.addEventListener("dblclick", () => {
    apply(root, null);
    writeLocal(KEY, "");
    resized();
  }, { signal });
  return bar;
}
