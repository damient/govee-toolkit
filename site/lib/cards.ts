import { type ListView, categoryOptions, isTested, members } from "./categories.ts";
import { capChips, hasDmx, pill, reachedCaps, order } from "./devices.ts";
import { escapeAttr, escapeHtml, fill, filled } from "./html.ts";
import { shapeIcon } from "./icons.ts";
import { picture, webpByWidth } from "./images.ts";
import { dmxMark } from "./mode-badge.ts";
import { localName, localStem } from "./device-names.ts";
import { bare, bySize, shapeText, sizeText, stem } from "./names.ts";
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
    const group = groups.get(key);
    if (group === undefined) groups.set(key, [d]);
    else group.push(d);
  }
  return [...groups.values()].map((models) => {
    const sorted = models.toSorted(bySize);
    const first = sorted[0];
    return { name: filled(first?.name) ? stem(first.name) : (first?.sku ?? ""), models: sorted };
  });
}

// A tested product leads, then a product with a photo: a reader matches the photo to the light.
const rank = (p: Product): number =>
  (p.models.some((d) => isTested(d)) ? 0 : 2) + (p.models.some((d) => d.image !== undefined) ? 0 : 1);

export function renderCards(template: string, devices: Device[], view: ListView, t: T): string {
  const shown = members(devices, view);
  const named = (p: Product): string => (p.models[0] === undefined ? p.name : localStem(p.models[0], t));
  const list = products(shown).toSorted((a, b) => rank(a) - rank(b) || named(a).localeCompare(named(b), t.lang));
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

const ABOVE_FOLD = 4;

const loading = (at: number): string => {
  if (at >= ABOVE_FOLD) return ' loading="lazy"';
  return at === 0 ? ' fetchpriority="high"' : "";
};

// 400 px covers a card at 2x density. The first photo is the largest image that the page paints.
function photo(p: Product, at: number): string {
  const image = p.models.find((d) => d.image !== undefined)?.image;
  if (image === undefined) return `<span class="product-shape">${shapeIcon(p.models[0]?.shape ?? p.models[0]?.family)}</span>`;
  const webp = webpByWidth(image).find((w) => w.width >= 400);
  return picture(image, webp?.src, `alt="" width="${image.width}" height="${image.height}"${loading(at)}`);
}

// One badge per model, a single model included.
function variants(p: Product, t: T): string {
  const sizes = p.models.map((d) => sizeText(d.name) + shapeText(d.name));
  const same = new Set(sizes).size === 1;
  const items = p.models
    .map((d) => {
      const size = same ? "" : sizeText(d.name);
      const shape = same ? "" : shapeText(d.name);
      const icon = shape ? shapeMark(shape, t) : "";
      return `<li><a class="variant" href="{{base}}devices/${escapeAttr(d.sku)}/" data-sku="${escapeAttr(d.sku)}">${escapeHtml(d.sku)}`
        + `${size || icon ? ` <span>${escapeHtml(size)}${icon}</span>` : ""}</a></li>`;
    })
    .join("");
  return `<ul class="variants">${items}</ul>`;
}

// A round or square mark in place of the word: the badge stays short.
function shapeMark(shape: string, t: T): string {
  const mark = shape === "round" ? '<circle cx="6" cy="6" r="4.5"/>' : '<rect x="1.5" y="1.5" width="9" height="9" rx="1"/>';
  const label = escapeAttr(t(`cards.shape_${shape}`));
  return `<svg class="variant-shape" viewBox="0 0 12 12" role="img" aria-label="${label}"><title>${label}</title>${mark}</svg>`;
}

function card(p: Product, at: number, t: T): string {
  const [first] = p.models;
  if (first === undefined) return "";
  const caps = [...new Set(p.models.flatMap((d) => reachedCaps(d)))].toSorted((a, b) => order(a) - order(b));
  const dmx = p.models.some((d) => hasDmx(d)) ? dmxMark() : "";
  const tested = p.models.some((d) => isTested(d));
  // The English name stays searchable beside the translation.
  const search = p.models.map((d) => [d.sku, d.name, localName(d, t), ...(d.aliases ?? [])].join(" ")).join("|").toLowerCase();
  const category = first.category ?? "";
  return `          <li class="product" data-search="${escapeAttr(search)}">
            <div class="product-photo">${photo(p, at)}</div>
            <div class="product-body">
              <p class="product-eyebrow">${escapeHtml(category ? t.category(category) : "")}${tested ? ` <span class="pill pill-full product-tested">${escapeHtml(t("cards.tested"))}</span>` : ""}</p>
              <h2><a href="{{base}}devices/${escapeAttr(first.sku)}/">${escapeHtml(filled(first.name) ? localStem(first, t) : p.name)}</a></h2>
              ${variants(p, t)}
              <div class="product-caps">${caps.length > 0 ? capChips(caps, t) : pill("unknown", t)}${dmx}</div>
            </div>
          </li>`;
}
