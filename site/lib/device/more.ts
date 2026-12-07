// The end of the model page: the setup, developer and DMX tabs, and the
// other models of the same kind.

import { categoryUrl } from "../categories.ts";
import { similarSkus } from "./facts.ts";
import { dmx } from "../device-dmx.ts";
import { usage } from "../device-usage.ts";
import { setupPane } from "./sections.ts";
import { hasDmx, thumb } from "../devices.ts";
import { shapeIcon } from "../icons.ts";
import { escapeAttr, escapeHtml, filled } from "../html.ts";
import type { T } from "../locales.ts";
import { tabList } from "../tabs.ts";
import type { Device, Reference } from "../types.ts";

function devPane(d: Device, reference: Reference, t: T): string {
  return `<div class="device-pane">
          <div class="device-pane-text">
            <h2>${escapeHtml(t("model.dev_title"))}</h2>
            <p>${escapeHtml(t("model.dev_text"))}</p>
          </div>
          <div class="device-commands prose">${usage(d, reference, t)}</div>
        </div>`;
}

// The tab is not the first one, so the channel tables show in full.
function dmxPane(d: Device, t: T): string {
  return `<div class="device-pane">
          <div class="device-pane-text">
            <h2>${escapeHtml(t("model.dmx_title"))}</h2>
            <p>${escapeHtml(t("model.dmx_text"))}</p>
          </div>
          <div class="device-dmx prose">${dmx(d, t)}</div>
        </div>`;
}

/** The setup, the code, and DMX where the model has a channel table. Empty
 * where no mode reaches the model. */
export function audience(d: Device, reference: Reference, t: T): string {
  const setup = setupPane(d, t);
  if (setup === "") return "";
  const panes: [string, string][] = [[t("model.tab_setup"), setup], [t("model.tab_dev"), devPane(d, reference, t)]];
  if (hasDmx(d)) panes.push([t("model.tab_dmx"), dmxPane(d, t)]);
  return `<section class="device-block device-audience" id="setup">${tabList("device-audience", t("model.audience"), "device", panes)}</section>`;
}

// A block shows 2 rows of 3 cards at most. The link to the category takes
// one card of the nearest models.
const SIMILAR = 6;
const RELATED = 5;

// `art` is the photo of the model, or the icon of its shape.
const linkCard = (art: string, name: string, sku: string, href?: string): string => {
  const text = `<span class="device-link-text"><span class="device-link-name" title="${escapeAttr(name)}">${escapeHtml(name)}</span><span class="device-link-sku">${escapeHtml(sku)}</span></span>`;
  const body = `<span class="device-link-art">${art}</span>${text}`;
  return href === undefined ? `<span class="card device-link-card">${body}</span>` : `<a class="card device-link-card" href="${escapeAttr(href)}">${body}</a>`;
};

/** The SKUs of the similar block, from `similarSkus()`. The related block
 * leaves them out. */
export const similarShown = (d: Device, pages: Device[]): string[] => similarSkus(d, pages).slice(0, SIMILAR);

/** The aliases and candidates of the model, as the first page lists them. A
 * SKU that the site has no page for shows without a link. */
export function similar(d: Device, skus: string[], pages: Device[], t: T): string {
  if (skus.length === 0) return "";
  const cards = skus.map((sku) => {
    const page = pages.find((o) => o.sku === sku);
    // A SKU with no page is a similar product: it takes the shape of the model.
    return page === undefined
      ? linkCard(shapeIcon(d.shape ?? d.family), sku, sku)
      : linkCard(thumb(page), filled(page.name) ? page.name : sku, sku, `{{base}}devices/${sku}/`);
  });
  return `<section class="device-block device-similar">
      <h2>${escapeHtml(t("model.similar"))}</h2>
      <div class="device-links" data-halo>${cards.join("")}</div>
    </section>`;
}

const prefix = (a: string, b: string): number => {
  let n = 0;
  while (n < a.length && a[n] === b[n]) n += 1;
  return n;
};

// The digits after the shared prefix, so H6020 sits nearer to H6022 than H6051.
const tail = (s: string, from: number): number => Number(s.slice(from).replaceAll(/\D/gu, "").padEnd(4, "0").slice(0, 4));

// The models of the same category whose SKU is nearest: the longest shared
// prefix, then the smallest numeric gap. A similar model is left out: the
// block above lists it.
function kin(d: Device, near: string[], pages: Device[]): Device[] {
  const same = (o: Device) => (d.category === undefined ? filled(d.family) && o.family === d.family : o.category === d.category);
  const shown = new Set(near);
  return pages
    .filter((o) => o.sku !== d.sku && !shown.has(o.sku) && same(o))
    .map((o) => {
      const p = prefix(d.sku, o.sku);
      return { o, p, gap: Math.abs(tail(d.sku, p) - tail(o.sku, p)) };
    })
    .toSorted((a, b) => b.p - a.p || a.gap - b.gap)
    .map(({ o }) => o)
    .slice(0, RELATED);
}

/** Other models of the same category, and a link to the category page.
 * Empty where no other model shares the category. */
export function related(d: Device, near: string[], pages: Device[], t: T): string {
  const others = kin(d, near, pages).map((o) => linkCard(thumb(o), filled(o.name) ? o.name : o.sku, o.sku, `{{base}}devices/${o.sku}/`));
  if (others.length === 0) return "";
  if (d.category !== undefined) {
    others.push(linkCard(shapeIcon(d.shape ?? d.family), t("model.browse"), t.category(d.category), `{{base}}${categoryUrl(d.category)}`));
  }
  const heading = d.category === undefined ? t("model.related") : t("model.related_in", { category: t.category(d.category) });
  return `<section class="device-block">
      <h2>${escapeHtml(heading)}</h2>
      <div class="device-links" data-halo>${others.join("")}</div>
    </section>`;
}
