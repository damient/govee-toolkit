declare const STUDIO_FAMILY_ICONS: Record<string, string>;

const SVG = "http://www.w3.org/2000/svg";

/** A family or a category of the LAN list that takes the icon of another family. */
const SAME: Record<string, string> = {
  "rgbic-strip": "rgbic-neon-rope",
  "RGBIC Strip Lights": "rgbic-neon-rope",
  "RGB Strip Lights": "rgbic-neon-rope",
  "Strip Lights": "rgbic-neon-rope",
  "Neon Rope Light": "rgbic-neon-rope",
};

export interface Kind {
  family: string | null;
  /** The category of a listed model, whose family is the generic one of the listing. */
  category?: string | null;
}

function iconOf({ family, category }: Kind): string | undefined {
  for (const key of [family, category]) {
    if (key === null || key === undefined) continue;
    const icon = STUDIO_FAMILY_ICONS[SAME[key] ?? key];
    if (icon !== undefined) return icon;
  }
  return undefined;
}

/** The shapes are build-time data, not text from the network. */
export function familyIcon(light: Kind): SVGSVGElement {
  const inner = iconOf(light) ?? STUDIO_FAMILY_ICONS["other"] ?? "";
  const source = `<svg xmlns="${SVG}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${inner}</svg>`;
  const root = new DOMParser().parseFromString(source, "image/svg+xml").documentElement;
  if (root instanceof SVGSVGElement) return root;
  return document.createElementNS(SVG, "svg");
}
