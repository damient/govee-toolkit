// The page of one model. Every fact comes from the catalog. The text of the
// device file stays in English: a name, a family, a note.

import { deviceTrail } from "../categories.ts";
import { crumbs } from "../crumbs.ts";
import { describe, joined } from "./facts.ts";
import { hasDmx, reached } from "../devices.ts";
import { escapeAttr, escapeHtml, filled } from "../html.ts";
import { dmxBadge, modeBadge } from "../mode-badge.ts";
import type { T } from "../locales.ts";
import type { Crumb, Device, Reference } from "../types.ts";
import { faqLinkedData, questions } from "./faq.ts";
import { audience, related, similar } from "./more.ts";
import { cards } from "./caps.ts";
import { glance } from "./sections.ts";

/**
 * Builds the page of one model. The caller emits it: this returns the URL, the
 * title, the description, the body and the breadcrumb, and never touches the
 * file system.
 */
export function devicePage(d: Device, reference: Reference, pages: Device[], t: T) {
  const trail = deviceTrail(d, t);
  const title = filled(d.name) ? `Govee ${d.sku} (${d.name})` : `Govee ${d.sku}`;
  const body = `<div class="device">
  <div class="shell">
    ${hero(d, trail, t)}
    ${cards(d, t)}
    ${audience(d, reference, t)}
    <section class="device-pair">
      ${glance(d, t)}
    </section>
    ${questions(d, t)}
    ${similar(d, pages, t)}
    ${related(d, pages, t)}
    <p class="endcta"><a class="btn" href="{{base}}devices/">${escapeHtml(t("model.discover"))}</a></p>
  </div>
</div>`;
  return { url: `devices/${d.sku}/`, title, description: describe(d, t), body, breadcrumb: trail, faq: faqLinkedData(d, t), ...preview(d) };
}

function points(d: Device, t: T): string[] {
  const modes = reached(d);
  const caps = d.capabilities ?? {};
  const out: string[] = [];
  if (modes.includes("lan")) out.push(t("model.point_lan"));
  else if (modes.includes("ble")) out.push(t("model.point_ble"));
  if ("music" in caps) out.push(t("model.point_music"));
  if (filled(d.verified?.date)) out.push(t("model.point_verified"));
  return out;
}

// Each way to reach the model, in words a buyer reads. The breadcrumb names
// the category.
function badges(d: Device, t: T): string {
  const list = [...reached(d).map((m) => modeBadge(m, t(`model.badge_${m}`))), hasDmx(d) ? dmxBadge() : ""]
    .filter((b) => b !== "");
  return list.length === 0 ? "" : `<p class="device-badges">${list.join("")}</p>`;
}

// What the toolkit does with the model. A tested model opens on its own
// sentence, `model.intro.<SKU>`, where the strings carry one.
function lede(d: Device, t: T): string {
  const paths = reached(d).map((m) => t(`model.path_${m}`));
  if (paths.length === 0) return describe(d, t);
  const vars = { paths: joined(paths, t), ways: t(hasDmx(d) ? "model.ways_dmx" : "model.ways") };
  const intro = `model.intro.${d.sku}`;
  const model = filled(d.name) ? `${d.sku} (${d.name})` : d.sku;
  const text = t.has(intro) ? `${t(intro)} ${t("model.lede_model", vars)}` : t("model.lede_named", { ...vars, model });
  return d.listing === undefined ? text : `${text} ${t("model.description_untested")}`;
}

const alt = (d: Device): string => (filled(d.name) ? `Govee ${d.sku} ${d.name}` : `Govee ${d.sku}`);

// The photo is the largest element of the first screen, so it loads first.
// A model with no photo shows none: the text takes the width.
function photo(d: Device): string {
  const image = d.image;
  if (image === undefined) return "";
  // The JPG closes the WebP list where it is wider than every WebP file: a
  // screen that needs more pixels takes it over an enlarged WebP.
  const webp = image.webp ?? [];
  const wider = webp.every((w) => w.width < image.width) ? [{ src: image.src, width: image.width }] : [];
  const srcset = [...webp, ...wider].map((w) => `${w.src} ${w.width}w`).join(", ");
  const source = webp.length === 0
    ? ""
    : `<source type="image/webp" srcset="${escapeAttr(srcset)}" sizes="(min-width: 960px) 400px, 100vw">`;
  return `<div class="device-visual"><figure class="device-photo"><picture>${source}<img src="${escapeAttr(image.src)}" alt="${escapeAttr(alt(d))}"`
    + ` width="${image.width}" height="${image.height}" fetchpriority="high" decoding="async"></picture></figure></div>`;
}

/** The link preview of the page: the crop for it, else the photo. */
const preview = (d: Device) => {
  const image = d.image;
  if (image === undefined) return {};
  const { src, width, height } = image.og ?? image;
  return { image: { src, width, height, alt: alt(d) } };
};

function hero(d: Device, trail: Crumb[], t: T): string {
  const list = points(d, t).map((p) => `<li><span class="device-tick" aria-hidden="true">✓</span>${escapeHtml(p)}</li>`).join("");
  const heading = filled(d.name) ? `${d.sku} - ${escapeHtml(d.name)}` : d.sku;
  return `<section class="device-hero">
      ${crumbs(trail, t)}
      <div class="device-head">
        <h1>${heading}</h1>
        ${badges(d, t)}
      </div>
      <div class="device-hero-grid">
        ${photo(d)}
        <div class="device-intro">
          <p class="device-lede">${escapeHtml(lede(d, t))}</p>
          ${list === "" ? "" : `<ul class="device-points">${list}</ul>`}
          <div class="device-ctas">
            <a class="btn" href="#setup">${escapeHtml(t("model.setup_link"))}</a>
          </div>
        </div>
      </div>
    </section>`;
}
