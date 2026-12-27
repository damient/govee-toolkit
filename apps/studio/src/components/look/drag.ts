export interface DragEvents {
  begin(): void;
  /** Outside a drag, a key press or a button changed the selection. */
  changed(): void;
  end(): void;
}

function span(from: number, to: number, columns: number | null, count: number): number[] {
  if (columns === null) {
    const [low, high] = from < to ? [from, to] : [to, from];
    return Array.from({ length: high - low + 1 }, (_, index) => low + index);
  }
  const [rowA, rowB] = [Math.floor(from / columns), Math.floor(to / columns)];
  const [colA, colB] = [from % columns, to % columns];
  const cells: number[] = [];
  for (let row = Math.min(rowA, rowB); row <= Math.max(rowA, rowB); row += 1) {
    for (let col = Math.min(colA, colB); col <= Math.max(colA, colB); col += 1) {
      const cell = row * columns + col;
      if (cell < count) cells.push(cell);
    }
  }
  return cells;
}

function reset(picked: Set<number>, base: Set<number>, cells: number[], adding: boolean): void {
  picked.clear();
  for (const cell of base) picked.add(cell);
  for (const cell of cells) {
    if (adding) picked.add(cell);
    else picked.delete(cell);
  }
}

export const held = (event: MouseEvent | KeyboardEvent): boolean => event.shiftKey || event.ctrlKey || event.metaKey;

/** A touch drag keeps its first target, so read the point. */
function cellAt(cells: HTMLElement[], event: PointerEvent): number {
  const target = document.elementFromPoint(event.clientX, event.clientY);
  return target instanceof HTMLElement ? cells.indexOf(target) : -1;
}

/** With Shift, Ctrl or Cmd held, a drag from a selected cell takes the span out. Else the selection ends with the drag. */
export function dragSelect(
  area: HTMLElement,
  cells: HTMLElement[],
  picked: Set<number>,
  columns: number | null,
  draw: () => void,
  events: DragEvents,
): void {
  let anchor = -1;
  let last = -1;
  let adding = true;
  let keep = false;
  let base = new Set<number>();
  const at = (event: PointerEvent): number => cellAt(cells, event);
  const reach = (zone: number): void => {
    if (zone < 0 || anchor < 0 || zone === last) return;
    last = zone;
    reset(picked, base, span(anchor, zone, columns, cells.length), adding);
    draw();
    events.changed();
  };
  area.addEventListener("pointerdown", (event) => {
    const zone = at(event);
    if (zone < 0) return;
    event.preventDefault();
    keep = held(event);
    base = keep ? new Set(picked) : new Set();
    adding = !keep || !picked.has(zone);
    anchor = zone;
    last = -1;
    events.begin();
    reach(zone);
  });
  area.addEventListener("pointermove", (event) => {
    reach(at(event));
  });
  const stop = (): void => {
    if (anchor < 0) return;
    anchor = -1;
    if (!keep) {
      picked.clear();
      draw();
    }
    events.end();
  };
  area.addEventListener("pointerup", stop);
  area.addEventListener("pointercancel", stop);
  area.addEventListener("pointerleave", stop);
}

/** The watch stops once `node` leaves the page. */
export function clearOnRelease(node: HTMLElement, picked: Set<number>, draw: () => void): void {
  const release = (event: KeyboardEvent): void => {
    if (!node.isConnected) {
      document.removeEventListener("keyup", release);
      return;
    }
    if (held(event) || picked.size === 0) return;
    picked.clear();
    draw();
  };
  document.addEventListener("keyup", release);
}
