/** Characters that fit on a line of a key at the default font size. */
const WIDTH = 9;
const LINES = 3;

/** Stream Deck wraps no title. Breaks at the spaces, and cuts what does not fit. */
export function wrap(name: string): string {
  const lines: string[] = [];
  for (const word of name.trim().split(/\s+/u)) {
    const last = lines.at(-1);
    if (last !== undefined && last.length + 1 + word.length <= WIDTH) lines[lines.length - 1] = `${last} ${word}`;
    else lines.push(word.slice(0, WIDTH));
  }
  return lines.slice(0, LINES).join("\n");
}
