import { partOfPath } from "../../core/router.ts";

/** Server IDs are `grid-<n>`. */
export const NEW_GRID = "new";

const PADS_BASE = "stage-pads";

export const padsHref = (grid: string): string => `/${PADS_BASE}/${encodeURIComponent(grid)}`;

export const gridOfPath = (): string | null => partOfPath(PADS_BASE);
