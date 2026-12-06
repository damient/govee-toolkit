// The mode badge, used wherever a mode is named. The label is the mode in
// capitals: it reads as a label beside the DMX badge, and the word itself is
// the one the reader types on the command line and writes in a configuration
// file.

import { MODES } from "./config.ts";
import { escapeHtml } from "./html.ts";
import { badgeIcon, modeIcon } from "./icons.ts";
import type { Mode } from "./types.ts";

const badge = (kind: string, iconHtml: string, text: string): string =>
  `<span class="mbadge mbadge-${kind}">${iconHtml}${text}</span>`;

const mark = (kind: string, iconHtml: string, name: string): string =>
  `<span class="mbadge mbadge-${kind} mbadge-mini" data-tip="${name}">${iconHtml}<span class="visually-hidden">${name}</span></span>`;

/** One badge, naming the mode. `label` replaces the mode name, as plain text. */
export function modeBadge(mode: Mode, label?: string): string {
  return badge(mode, modeIcon(mode), label === undefined ? mode.toUpperCase() : escapeHtml(label));
}

/** The same badge with the icon alone, for a row that already carries a word.
 * The name stays in the markup, for a screen reader and for a pointer. */
export function modeMark(mode: Mode): string {
  return mark(mode, modeIcon(mode), mode);
}

export function dmxMark(): string {
  return mark("dmx", badgeIcon("dmx"), "DMX");
}

/** One badge, saying the model answers a DMX channel table. It names an
 * input and not a mode, so it takes the neutral tint. */
export function dmxBadge(): string {
  return badge("dmx", badgeIcon("dmx"), "DMX");
}

/** One `{{badge_<mode>}}` variable per mode, so a static page names a mode
 * with the same component the model pages use. For `fill()`. */
export function modeBadges(): Record<string, string> {
  return Object.fromEntries(MODES.map((m) => [`badge_${m}`, modeBadge(m)]));
}
