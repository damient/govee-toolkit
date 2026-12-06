// The device list as cards: one card per product, the models of one name in
// other lengths under it. Nothing here names a model or a command.

import { type ListView, categoryOptions, isTested, members } from "./categories.ts";
import { capChips, hasDmx, pill, reachedCaps, order } from "./devices.ts";
import { escapeAttr, escapeHtml, fill, filled } from "./html.ts";
import { shapeIcon } from "./icons.ts";
import { dmxMark } from "./mode-badge.ts";
import { bare, size, sizeText, stem } from "./names.ts";
import type { T } from "./locales.ts";
import type { Device } from "./types.ts";

interface Product {
  name: string;
  /** From the shortest to the longest. */
  models: Device[];
}

/** The models grouped by name. A model with no name stands alone under its SKU. */
export function products(devices: Device[]): Product[] {
  const groups = new Map<string, Device[]>();
  for (const d of devices) {
    const key = d.name ? bare(d.name) : `#${d.sku}`;
    groups.set(key, [...(groups.get(key) ?? []), d]);
  }
  return [...groups.values()].map((models) => {
    const sorted = models.toSorted((a, b) => size(a.name) - size(b.name) || a.sku.localeCompare(b.sku));
    const first = sorted[0];
    return { name: filled(first?.name) ? stem(first.name) : (first?.sku ?? ""), models: sorted };
  });
}

// A tested product leads, then a product with a photo: the photo is what a
// reader matches against the light in front of them.
const rank = (p: Product): number =>
  (p.models.some((d) => isTested(d)) ? 0 : 2) + (p.models.some((d) => d.image !== undefined) ? 0 : 1);

export function renderCards(template: string, devices: Device[], view: ListView, t: T): string {
  const shown = members(devices, view);
  const list = products(shown).toSorted((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name));
  const suffix = view.kind === "all" ? "" : `_${view.kind}`;
  const vars = view.kind === "category" ? { name: t.category(view.name) } : undefined;
  return fill(template, {
    devices_cards: list.map((p, at) => card(p, at, t)).join("\n"),
    devices_categories: categoryOptions(devices, view, t),
    devices_total: String(shown.length),
    devices_heading: escapeHtml(t(`list.heading${suffix}`, vars)),
    devices_scope: escapeAttr(t(`list.scope${suffix}`, vars)),
  });
}

// The cards that the first screen shows: two rows of two.
const ABOVE_FOLD = 4;

const loading = (at: number): string => {
  if (at >= ABOVE_FOLD) return ' loading="lazy"';
  return at === 0 ? ' fetchpriority="high"' : "";
};

// The largest WebP that a card of 2x density needs, else the original. A
// photo of the first screen loads at once, and the first one first: it is the
// largest image that the page paints.
function photo(p: Product, at: number): string {
  const image = p.models.find((d) => d.image !== undefined)?.image;
  if (image === undefined) return `<span class="product-shape">${shapeIcon(p.models[0]?.shape ?? p.models[0]?.family)}</span>`;
  const webp = [...(image.webp ?? [])].toSorted((a, b) => a.width - b.width).find((w) => w.width >= 400);
  const source = webp === undefined ? "" : `<source type="image/webp" srcset="${escapeAttr(webp.src)}">`;
  return `<picture>${source}<img src="${escapeAttr(image.src)}" alt="" width="${image.width}" height="${image.height}"`
    + `${loading(at)} decoding="async"></picture>`;
}

// One badge per model, a single model included. A size that every model
// shares tells the models apart from nothing.
function variants(p: Product): string {
  const sizes = p.models.map((d) => sizeText(d.name));
  const same = new Set(sizes).size === 1;
  const items = p.models
    .map((d, at) => {
      const label = same ? "" : (sizes[at] ?? "");
      return `<li><a class="variant" href="{{base}}devices/${escapeAttr(d.sku)}/" data-sku="${escapeAttr(d.sku)}">${escapeHtml(d.sku)}`
        + `${label ? ` <span>${escapeHtml(label)}</span>` : ""}</a></li>`;
    })
    .join("");
  return `<ul class="variants">${items}</ul>`;
}

function card(p: Product, at: number, t: T): string {
  const [first] = p.models;
  if (first === undefined) return "";
  const caps = [...new Set(p.models.flatMap((d) => reachedCaps(d)))].toSorted((a, b) => order(a) - order(b));
  const dmx = p.models.some((d) => hasDmx(d)) ? dmxMark() : "";
  const tested = p.models.some((d) => isTested(d));
  const search = p.models.map((d) => [d.sku, d.name, ...(d.aliases ?? [])].join(" ")).join("|").toLowerCase();
  const category = first.category ?? "";
  return `          <li class="product" data-search="${escapeAttr(search)}">
            <div class="product-photo">${photo(p, at)}</div>
            <div class="product-body">
              <p class="product-eyebrow">${escapeHtml(category ? t.category(category) : "")}${tested ? ` <span class="product-tested">${escapeHtml(t("cards.tested"))}</span>` : ""}</p>
              <h2><a href="{{base}}devices/${escapeAttr(first.sku)}/">${escapeHtml(p.name)}</a></h2>
              ${variants(p)}
              <div class="product-caps">${caps.length > 0 ? capChips(caps, t) : pill("unknown", t)}${dmx}</div>
            </div>
          </li>`;
}
