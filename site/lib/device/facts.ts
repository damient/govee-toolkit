// The facts of a model that more than one block of its page states.

import { hasDmx, reached } from "../devices.ts";
import { filled } from "../html.ts";
import type { T } from "../locales.ts";
import type { Device, Mode } from "../types.ts";

/** The meta description of a model page. */
export function describe(d: Device, t: T): string {
  const paths = reached(d).map((m: Mode) => t(`model.path_${m}`));
  const names = { sku: d.sku, name: d.name };
  const what = paths.length > 0
    ? t("model.description_reach", { ...names, paths: joined(paths, t), dmx: hasDmx(d) ? t("model.description_dmx") : "" })
    : t("model.description_probe", names);
  if (filled(d.verified?.date)) return `${what} ${t("model.description_verified", { date: d.verified.date })}`;
  return d.listing === undefined ? what : `${what} ${t("model.description_untested")}`;
}

/** The words, joined with commas and the word for "and". */
export function joined(words: string[], t: T): string {
  return words.length < 2 ? (words[0] ?? "") : `${words.slice(0, -1).join(", ")} ${t("model.and")} ${words.at(-1)}`;
}

// A link goes both ways: a model also lists the file that names it and its other SKUs.
export function similarSkus(d: Device, pages: Device[]): string[] {
  const skus = new Set([...(d.aliases ?? []), ...(d.candidate_aliases ?? [])]);
  for (const o of pages) {
    const group = [o.sku, ...(o.aliases ?? []), ...(o.candidate_aliases ?? [])];
    if (!group.includes(d.sku) || o.sku === d.sku) continue;
    for (const s of group) skus.add(s);
  }
  skus.delete(d.sku);
  return [...skus];
}
