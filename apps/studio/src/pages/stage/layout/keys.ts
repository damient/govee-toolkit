import { type Tool, changed, checkpoint, newId, object, redo, remove, round, select, state, undo } from "./model.ts";

export function tool(name: Tool, placing: string | null = null): void {
  Object.assign(state, { tool: name, placing, ghost: null, draft: null });
  changed({ save: false });
}

export function duplicate(): void {
  const o = state.selection?.kind === "object" ? object(state.selection.id) : undefined;
  if (!o) return;
  checkpoint();
  const copy = structuredClone(o);
  copy.id = newId(o.label);
  copy.position = [round(copy.position[0] + 0.25), round(copy.position[1] + 0.25), copy.position[2]];
  state.objects.push(copy);
  state.selection = { kind: "object", id: copy.id };
  changed();
}

export function erase(): void {
  if (!state.selection) return;
  checkpoint();
  remove(state.selection);
  changed();
}

export interface ViewActions {
  rotate: (step: number) => void;
  fit: () => void;
}

/** Undo, redo and duplicate, with Cmd or Ctrl. */
function command(event: KeyboardEvent, key: string): void {
  if (key === "z" && event.shiftKey) redo();
  else if (key === "z") undo();
  else if (key === "y") redo();
  else if (key === "d") duplicate();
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
      if (event.metaKey || event.ctrlKey) command(event, key);
      else if (key === "v") tool("select");
      else if (key === "b") tool("block");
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
