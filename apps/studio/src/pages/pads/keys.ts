// The keys of the pads: the first four rows of the keyboard, by the place of the key.

const ROWS: readonly (readonly string[])[] = [
  ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8"],
  ["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI"],
  ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK"],
  ["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma"],
];

/** A browser with no layout map keeps the US names. */
const names = new Map<string, string>();

interface LayoutMap {
  get(code: string): string | undefined;
}

function isLayout(value: unknown): value is { getLayoutMap(): Promise<LayoutMap> } {
  return typeof value === "object" && value !== null && "getLayoutMap" in value && typeof value.getLayoutMap === "function";
}

export function readLayout(done: () => void): void {
  const keyboard: unknown = Reflect.get(navigator, "keyboard");
  if (!isLayout(keyboard) || names.size > 0) return;
  keyboard
    .getLayoutMap()
    .then((map) => {
      for (const code of ROWS.flat()) {
        const text = map.get(code);
        if (text !== undefined) names.set(code, text.toUpperCase());
      }
      done();
    })
    .catch(() => null);
}

function usName(code: string): string {
  if (code === "Comma") return ",";
  return code.replace(/^(Digit|Key)/u, "");
}

function codeOf(at: number, columns: number): string | null {
  return ROWS[Math.floor(at / columns)]?.[at % columns] ?? null;
}

export function keyName(at: number, columns: number): string | null {
  const code = codeOf(at, columns);
  return code === null ? null : (names.get(code) ?? usName(code));
}

export function cellOf(code: string, columns: number, rows: number): number | null {
  const row = ROWS.findIndex((keys) => keys.includes(code));
  const column = row === -1 ? -1 : (ROWS[row]?.indexOf(code) ?? -1);
  if (row === -1 || row >= rows || column >= columns) return null;
  return row * columns + column;
}
