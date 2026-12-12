/** The grid part of the path of a grid that the server does not have yet. Server IDs are `grid-<n>`. */
export const NEW_GRID = "new";

/** The Stage page lists the grids: a grid opens under it. */
export const PADS_BASE = "stage-pads";

export const padsHref = (grid: string): string => `/${PADS_BASE}/${encodeURIComponent(grid)}`;

/** The grid of the address under `/stage-pads/`, or `null` on `/stage-pads`. */
export function gridOfPath(): string | null {
  const part = /^\/stage-pads\/([^/]+)\/?$/u.exec(location.pathname)?.[1];
  if (part === undefined) return null;
  try {
    return decodeURIComponent(part);
  } catch {
    return null;
  }
}
