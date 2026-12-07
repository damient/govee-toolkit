// The pointer drag that the clips, the cues, the rows, the split bar and the playhead share.

export interface DragSpec {
  /** Pixels on `axis` before the drag starts: a smaller move stays a click. 0 starts at the first move. */
  threshold?: number;
  axis?: "x" | "y";
  /** Runs once, at the first move past the threshold. */
  begin?: () => void;
  /** Runs at each move after the start. */
  move: (event: PointerEvent) => void;
  /** Runs at the release or at a cancel. `moved` is false for a click. */
  end?: (moved: boolean, event: PointerEvent) => void;
}

/** Capture the pointer of `down` on `node`, and follow it until the release. */
export function pointerDrag(node: HTMLElement, down: PointerEvent, spec: DragSpec): void {
  const { threshold = 3, axis = "x" } = spec;
  const at = (event: PointerEvent): number => (axis === "x" ? event.clientX : event.clientY);
  const start = at(down);
  let moved = false;
  const done = new AbortController();
  node.setPointerCapture(down.pointerId);
  node.addEventListener("pointermove", (next) => {
    if (!moved) {
      if (Math.abs(at(next) - start) < threshold) return;
      moved = true;
      spec.begin?.();
    }
    spec.move(next);
  }, { signal: done.signal });
  const end = (last: PointerEvent): void => {
    done.abort();
    spec.end?.(moved, last);
  };
  node.addEventListener("pointerup", end, { signal: done.signal });
  node.addEventListener("pointercancel", end, { signal: done.signal });
}
