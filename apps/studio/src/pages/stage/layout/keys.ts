import { historyKey } from "../history.ts";
import { type Tool, changed, checkpoint, newId, object, redo, remove, round, select, state, undo } from "./model.ts";
import { endDrawing, undoPoint } from "./draw.ts";
import { dropJoint } from "./free.ts";
import { kindOf, single } from "./furniture.ts";

export function tool(name: Tool, placing: string | null = null): void {
  Object.assign(state, { tool: name, placing, ghost: null, draft: null });
  // The block tool shows its options alone in the panel: nothing stays selected.
  if (name === "block") Object.assign(state, { selection: null, choosing: false });
  // The group tool starts from the selection. Another tool lets the group go.
  if (name === "group" && state.selection) Object.assign(state, { group: [state.selection], selection: null });
  if (name !== "group") Object.assign(state, { group: [], marquee: null });
  changed({ save: false });
}

export function duplicate(): void {
  const o = state.selection?.kind === "object" ? object(state.selection.id) : undefined;
  if (!o || single(kindOf(o))) return;
  checkpoint();
  const copy = structuredClone(o);
  copy.id = newId(o.label);
  copy.position = [round(copy.position[0] + 0.25), round(copy.position[1] + 0.25), copy.position[2]];
  state.objects.push(copy);
  state.selection = { kind: "object", id: copy.id };
  changed();
}

export function erase(): void {
  if (state.joint) {
    dropJoint(state.joint.id, state.joint.index);
    return;
  }
  const gone = state.selection ? [state.selection] : [...state.group];
  if (gone.length === 0) return;
  checkpoint();
  for (const m of gone) remove(m);
  changed();
}

export interface ViewActions {
  rotate: (step: number) => void;
  fit: () => void;
}

function command(event: KeyboardEvent, key: string): void {
  if (historyKey(event, undo, redo) || key !== "d") return;
  duplicate();
  event.preventDefault();
}

/** While the user draws a strip: Enter or Escape ends the drawing, Backspace takes back the last joint. */
function drawKey(event: KeyboardEvent, key: string): void {
  if (key === "enter" || key === "escape") endDrawing();
  else if (key === "backspace" || key === "delete") undoPoint();
  else return;
  event.preventDefault();
}

/** The keys of the layout. A key in a field does nothing here. */
export function keys(actions: ViewActions, signal: AbortSignal): void {
  addEventListener(
    "keydown",
    (event) => {
      if (event.target instanceof Element && event.target.closest("input, select, textarea, [contenteditable]")) return;
      const key = event.key.toLowerCase();
      if (state.drawing) {
        drawKey(event, key);
        return;
      }
      if (event.metaKey || event.ctrlKey) command(event, key);
      else if (key === "v") tool("select");
      else if (key === "b") tool("block");
      else if (key === "g") tool("group");
      else if (key === "q") actions.rotate(-1);
      else if (key === "e") actions.rotate(1);
      else if (key === "f") actions.fit();
      else if (key === "escape") {
        tool("select");
        select(null);
      } else if (key === "delete" || key === "backspace") erase();
    },
    { signal },
  );
}
