// The facts of a model that more than one block of its page states.

import { hasDmx, reached } from "../devices.ts";
import { filled } from "../html.ts";
import { bare, bySize } from "../names.ts";
import type { T } from "../locales.ts";
import type { Device, Mode } from "../types.ts";

/** The ways that reach the model, as words of a sentence. */
export const paths = (d: Device, t: T): string[] => reached(d).map((m: Mode) => t(`model.path_${m}`));

/** The meta description of a model page. */
export function describe(d: Device, t: T): string {
  const ways = paths(d, t);
  const names = { sku: d.sku, name: d.name };
  const what = ways.length > 0
    ? t("model.description_reach", { ...names, paths: joined(ways, t), dmx: hasDmx(d) ? t("model.description_dmx") : "" })
    : t("model.description_probe", names);
  return filled(d.verified?.date) ? `${what} ${t("model.description_verified", { date: d.verified.date })}` : what;
}

/** The words, joined with commas and the word for "and". */
export function joined(words: string[], t: T): string {
  return words.length < 2 ? (words[0] ?? "") : `${words.slice(0, -1).join(", ")} ${t("model.and")} ${words.at(-1)}`;
}

// The other models of the same name, from the smallest size to the largest.
function sameName(d: Device, pages: Device[]): string[] {
  if (!filled(d.name)) return [];
  const name = bare(d.name);
  return pages
    .filter((o) => o.sku !== d.sku && filled(o.name) && bare(o.name) === name)
    .toSorted(bySize)
    .map((o) => o.sku);
}

// A link goes both ways: a model also lists the file that names it and its
// other SKUs. The models of the same name in another size follow.
export function similarSkus(d: Device, pages: Device[]): string[] {
  const skus = new Set([...(d.aliases ?? []), ...(d.candidate_aliases ?? [])]);
  for (const o of pages) {
    const group = [o.sku, ...(o.aliases ?? []), ...(o.candidate_aliases ?? [])];
    if (!group.includes(d.sku) || o.sku === d.sku) continue;
    for (const s of group) skus.add(s);
  }
  for (const s of sameName(d, pages)) skus.add(s);
  skus.delete(d.sku);
  return [...skus];
}
