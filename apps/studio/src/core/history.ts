/** Z undoes. Shift and Z, or Y, redoes. Answers `false` for another key. The caller checks Cmd or Ctrl. */
export function historyKey(event: KeyboardEvent, undo: () => void, redo: () => void): boolean {
  const key = event.key.toLowerCase();
  if (key === "z" && event.shiftKey) redo();
  else if (key === "z") undo();
  else if (key === "y") redo();
  else return false;
  event.preventDefault();
  return true;
}
