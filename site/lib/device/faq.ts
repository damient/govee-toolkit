// The questions of the model page. Each answer comes from the catalog, and
// a question shows only where the catalog can answer it. A question names the
// SKU: a search for the model finds it.

import { MODES } from "../config.ts";
import { plainText, type Section } from "../content.ts";
import { joined } from "./facts.ts";
import { hasDmx, label, order, reached, support } from "../devices.ts";
import { escapeAttr, escapeHtml, filled } from "../html.ts";
import type { T } from "../locales.ts";
import { faqData } from "../seo.ts";
import type { Device, Mode } from "../types.ts";

const question = (q: string, answer: string): string => `<details class="device-q">
          <summary>${escapeHtml(q)}<span class="device-plus" aria-hidden="true">+</span></summary>
          <div class="device-a">${answer}</div>
        </details>`;

// German capitalizes every noun, so a capability name keeps its case there.
const lower = (text: string, t: T): string => (t.lang === "de" ? text : text.toLocaleLowerCase(t.lang));

function modeLine(d: Device, mode: Mode, t: T): string {
  const caps = (d.modes?.[mode]?.capabilities ?? []).toSorted((a, b) => order(a) - order(b));
  const what = caps.length > 0
    ? joined(caps.map((c) => lower(label(c, t), t)), t)
    : lower(t(support(d, mode) === "unknown" ? "model.not_probed" : "model.not_available"), t);
  return `<p>${t("model.a_mode", { mode: escapeHtml(t(`model.badge_${mode}`)), caps: escapeHtml(what) })}</p>`;
}

// The tester stays out: the answer gives the date and the firmware.
function tested(d: Device, t: T): string {
  if (!filled(d.verified?.date)) return t("model.unverified");
  const firmware = filled(d.verified.firmware)
    ? t("model.on_firmware", { firmware: `<code>${escapeHtml(d.verified.firmware)}</code>` })
    : "";
  const date = `<time datetime="${escapeAttr(d.verified.date)}">${escapeHtml(d.verified.date)}</time>`;
  return t("model.verified_on", { by: "", date, firmware });
}

const para = (text: string): string => `<p>${escapeHtml(text)}</p>`;

// Each answer is HTML. The structured data takes its plain text.
function items(d: Device, t: T): Section[] {
  const modes = reached(d);
  const sku = { sku: d.sku };
  const caps = d.capabilities ?? {};
  const zones = caps["segments"]?.count ?? 0;
  const out: Section[] = [];
  const add = (title: string, answer: string): void => {
    out.push({ title, answer });
  };
  if (modes.length > 0) {
    const paths = joined(modes.map((m) => t(`model.path_${m}`)), t);
    add(t("model.q_computer", sku), para(t("model.a_computer", { ...sku, paths })));
  }
  if (modes.includes("lan")) add(t("model.q_offline", sku), para(t("model.a_offline_lan")));
  else if (modes.includes("ble")) add(t("model.q_offline", sku), para(t("model.a_offline_ble")));
  if ("music" in caps) add(t("model.q_music", sku), para(t("model.a_music")));
  if (zones > 1) add(t("model.q_zones", sku), para(t("model.a_zones", { count: zones })));
  if (hasDmx(d)) add(t("model.q_dmx", sku), `<p>${t("model.a_dmx")}</p>`);
  add(t("model.q_modes", sku), MODES.map((m) => modeLine(d, m, t)).join(""));
  if (d.listing === undefined) add(t("model.q_tested", sku), `<p>${tested(d, t)}</p>`);
  add(t("model.q_free"), para(t("model.a_free")));
  return out;
}

/** Questions whose answers come from the catalog. */
export function questions(d: Device, t: T): string {
  const list = items(d, t).map((item) => question(item.title, item.answer));
  return `<section class="device-block">
      <h2>${escapeHtml(t("nav.faq"))}</h2>
      <div class="device-faq">
        ${list.join("\n        ")}
      </div>
    </section>`;
}

/** The same questions as `FAQPage` structured data. */
export const faqLinkedData = (d: Device, t: T): Record<string, unknown> =>
  faqData(items(d, t).map((item) => ({ title: item.title, answer: plainText(item.answer) })));
