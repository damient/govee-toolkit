// Nothing here names a model or a command: the device files own them.

import { MODES } from "./config.ts";
import { escapeAttr, escapeHtml } from "./html.ts";
import { icon, shapeIcon, sharesMark } from "./icons.ts";
import type { T } from "./locales.ts";
import type { Device, Mode, Support } from "./types.ts";

// The order a reader looks for, not the order the catalog holds.
const CAPS = ["power", "color", "colortemp", "brightness", "music", "segments", "segment_brightness"];

const CAP_ORDER = new Map(CAPS.map((key, at) => [key, at]));

/** Sort rank of a capability key. An unknown key sorts last. */
export const order = (key: string): number => CAP_ORDER.get(key) ?? CAPS.length;

export const support = (device: Device, mode: Mode): Support => device.modes?.[mode]?.support ?? "unknown";

const REACHES = new Set<Support>(["full", "capped", "partial"]);

// An `unknown` mode that declares capabilities counts: a listed model has no other.
export const reached = (d: Device): Mode[] => MODES.filter((m) => REACHES.has(support(d, m))
  || (support(d, m) === "unknown" && (d.modes?.[m]?.capabilities?.length ?? 0) > 0));

export const CHECK = '<svg class="badge-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"'
  + ' stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'
  + '<path d="M4.5 12.6 9.4 17.5 19.5 7"/></svg>';
export const pill = (value: Support, t: T): string =>
  `<span class="pill pill-${value}">${value === "unknown" ? "?" : escapeHtml(t.or(`pill.${value}`, value))}</span>`;

/** A key such as `segment_brightness` as a reader reads it. */
export const label = (key: string, t: T): string => t.or(`cap.${key}`, key.replaceAll("_", " "));

/** The capabilities that a mode reaches, one per mark, in reading order. */
export function reachedCaps(d: Device): string[] {
  // Two capabilities that share a mark show once. The model page names both.
  return [...new Set(reached(d).flatMap((m) => d.modes?.[m]?.capabilities ?? []))]
    .filter((c) => !sharesMark(c))
    .toSorted((a, b) => order(a) - order(b));
}

/** One badge per capability, the name in its tooltip. */
export function capChips(caps: string[], t: T): string {
  const items = caps
    .map(
      (c) => `<li class="cap-chip" data-tip="${escapeAttr(label(c, t))}">${icon(c)}`
        + `<span class="visually-hidden">${escapeHtml(label(c, t))}</span></li>`,
    )
    .join("");
  return `<ul class="caps-row">${items}</ul>`;
}

export function hasDmx(d: Device): boolean {
  return (d.dmx?.personalities?.length ?? 0) > 0;
}

// The photo where the model has one, else the icon of its shape. The name
// beside it says what it shows, so the photo carries an empty alt. The
// smallest file serves: the image is a thumbnail.
export function thumb(d: Device): string {
  const image = d.image;
  if (image === undefined) return shapeIcon(d.shape ?? d.family);
  const small = [...(image.webp ?? [])].toSorted((a, b) => a.width - b.width)[0];
  const source = small === undefined ? "" : `<source type="image/webp" srcset="${escapeAttr(small.src)}">`;
  return `<picture>${source}<img class="thumb" src="${escapeAttr(image.src)}" alt="" width="56" height="56" loading="lazy" decoding="async"></picture>`;
}
