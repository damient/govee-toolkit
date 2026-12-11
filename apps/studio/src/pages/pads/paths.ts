import { pathOf } from "../../core/router.ts";

/** The grid part of the path of a grid that the server does not have yet. Server IDs are `grid-<n>`. */
export const NEW_GRID = "new";

export const padsHref = (grid: string): string => `${pathOf("pads")}/${encodeURIComponent(grid)}`;

/** The grid of the address under `/pads/`, or `null` on `/pads`. */
export function gridOfPath(): string | null {
  const part = /^\/pads\/([^/]+)\/?$/u.exec(location.pathname)?.[1];
  if (part === undefined) return null;
  try {
    return decodeURIComponent(part);
  } catch {
    return null;
  }
}
