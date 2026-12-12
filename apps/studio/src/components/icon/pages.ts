import { AUTOPILOT, LIBRARY, MOBILE, PADS, PADS_LIT, REMOTE, STAGE, icon } from "./icon.ts";

/** An icon: the `d` of a 24 × 24 stroked path, and a path that is filled too. */
export interface Glyph {
  d: string;
  solid?: string;
}

const HOME = "M5 12H3l9-9 9 9h-2M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-7M9 21v-6h6v6";
/** A point that sends waves to both sides: the live colors of the screen and of the sound. */
const LIVE =
  "M12 10.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3zM8.5 15.5a5 5 0 0 1 0-7M15.5 8.5a5 5 0 0 1 0 7M5.6 18.4a9 9 0 0 1 0-12.8M18.4 5.6a9 9 0 0 1 0 12.8";
const SETTINGS =
  "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM10.3 4.3a1.7 1.7 0 0 1 3.4 0 1.7 1.7 0 0 0 2.6 1.1 1.7 1.7 0 0 1 2.3 2.3 1.7 1.7 0 0 0 1.1 2.6 1.7 1.7 0 0 1 0 3.4 1.7 1.7 0 0 0-1.1 2.6 1.7 1.7 0 0 1-2.3 2.3 1.7 1.7 0 0 0-2.6 1.1 1.7 1.7 0 0 1-3.4 0 1.7 1.7 0 0 0-2.6-1.1 1.7 1.7 0 0 1-2.3-2.3 1.7 1.7 0 0 0-1.1-2.6 1.7 1.7 0 0 1 0-3.4 1.7 1.7 0 0 0 1.1-2.6 1.7 1.7 0 0 1 2.3-2.3 1.7 1.7 0 0 0 2.6-1.1z";

/** The icon of each page. The navigation, the title of the page and its cards take it from here, so that they match. */
export const PAGE_ICONS = {
  home: { d: HOME },
  library: { d: LIBRARY },
  pads: { d: PADS, solid: PADS_LIT },
  stage: { d: STAGE },
  autopilot: { d: AUTOPILOT },
  live: { d: LIVE },
  remote: { d: REMOTE },
  mobile: { d: MOBILE },
  settings: { d: SETTINGS },
} as const satisfies Record<string, Glyph>;

export type PageId = keyof typeof PAGE_ICONS;

export function glyph(of: Glyph): SVGSVGElement {
  return icon(of.d, of.solid);
}

export const pageIcon = (page: PageId): SVGSVGElement => glyph(PAGE_ICONS[page]);
