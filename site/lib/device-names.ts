// The names of the models in each language, from `content/names.json`: one entry is one product and its SKUs.
// An entry holds the name without its size. The size of the English name follows the translation.

import { join } from "node:path";
import { root } from "./config.ts";
import { filled } from "./html.ts";
import { isRecord, readJson } from "./json.ts";
import { shapeText, stem } from "./names.ts";
import type { T } from "./locales.ts";
import type { Device } from "./types.ts";

interface Entry {
  skus: string[];
  /** The English name without its size: a change to the English name makes the entry stale. */
  en: string;
  [lang: string]: unknown;
}

const path = join(root, "content/names.json");

function isEntry(value: unknown): value is Entry {
  if (!isRecord(value)) return false;
  const { skus, en, ...langs } = value;
  return Array.isArray(skus) && skus.length > 0 && skus.every((s) => typeof s === "string")
    && typeof en === "string" && Object.values(langs).every((v) => typeof v === "string");
}

const isFile = (value: unknown): value is { names: Entry[] } =>
  isRecord(value) && Array.isArray(value.names) && value.names.every(isEntry);

/** Sets `names` on each model that an entry names, and on the aliases of its file. Throws on an
 * unknown SKU, on a SKU that two entries name, and on an entry whose English name is not the model's. */
export async function attachNames(devices: Device[]): Promise<void> {
  const { names } = await readJson(path, isFile);
  const bySku = new Map(devices.map((d) => [d.sku, d]));
  const named = new Set<string>();
  for (const { skus, en, ...langs } of names) {
    const own = Object.fromEntries(Object.entries(langs).filter((e): e is [string, string] => typeof e[1] === "string"));
    for (const sku of skus) {
      const device = bySku.get(sku);
      if (device === undefined) throw new Error(`content/names.json: no model ${sku}`);
      if (named.has(sku)) throw new Error(`content/names.json: ${sku} is in two entries`);
      if (!filled(device.name) || stem(device.name) !== en) {
        throw new Error(`content/names.json: ${sku} is named "${device.name ?? ""}", not "${en}"`);
      }
      named.add(sku);
      device.names = own;
    }
  }
  for (const device of devices) {
    if (device.names === undefined) continue;
    for (const alias of device.aliases ?? []) {
      const other = bySku.get(alias);
      if (other !== undefined && other.names === undefined) other.names = device.names;
    }
  }
}

/** The name without its size, in the language of `t`. The English name where no translation exists. */
export function localStem(d: Device, t: T): string {
  if (!filled(d.name)) return d.sku;
  return d.names?.[t.lang] ?? stem(d.name);
}

/** The whole name in the language of `t`: the translation, then the size of the English name. */
export function localName(d: Device, t: T): string {
  if (!filled(d.name)) return "";
  const translated = d.names?.[t.lang];
  if (translated === undefined) return d.name;
  const size = d.name.slice(stem(d.name).length);
  const shape = shapeText(d.name);
  return translated + (shape ? size.replace(shape, t(`cards.shape_${shape}`).toLowerCase()) : size);
}
