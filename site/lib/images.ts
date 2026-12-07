// The photos of the models, from `content/images.json`. One entry is one
// photo and lists the SKUs it shows. The build fails on an entry that names no
// known model, or on a SKU that two entries name.

import { join } from "node:path";
import { root } from "./config.ts";
import { escapeAttr } from "./html.ts";
import { isRecord, readJson } from "./json.ts";
import type { Device, Image } from "./types.ts";

interface Entry extends Image {
  skus: string[];
}

const path = join(root, "content/images.json");

/** The WebP files of the photo, from the narrowest to the widest. */
export const webpByWidth = (image: Image): { src: string; width: number }[] =>
  (image.webp ?? []).toSorted((a, b) => a.width - b.width);

/**
 * The photo as a `<picture>`: a WebP `<source>` where `srcset` is set, and the
 * original in the `<img>`. `attrs` goes into the `<img>` tag as written, so
 * the caller escapes it.
 */
export function picture(image: Image, srcset: string | undefined, attrs: string, sizes?: string): string {
  const fit = sizes === undefined ? "" : ` sizes="${escapeAttr(sizes)}"`;
  const source = srcset === undefined ? "" : `<source type="image/webp" srcset="${escapeAttr(srcset)}"${fit}>`;
  return `<picture>${source}<img src="${escapeAttr(image.src)}" ${attrs} decoding="async"></picture>`;
}

const isSize = (value: unknown): value is number => Number.isInteger(value) && Number(value) > 0;
const isUrl = (value: unknown): value is string => typeof value === "string" && value.startsWith("https://");

function isEntry(value: unknown): value is Entry {
  if (!isRecord(value)) return false;
  const { src, width, height, skus, webp, og } = value;
  return isUrl(src) && isSize(width) && isSize(height)
    && Array.isArray(skus) && skus.length > 0 && skus.every((s) => typeof s === "string")
    && (webp === undefined || (Array.isArray(webp) && webp.every((w) => isRecord(w) && isUrl(w.src) && isSize(w.width))))
    && (og === undefined || (isRecord(og) && isUrl(og.src) && isSize(og.width) && isSize(og.height)));
}

const isFile = (value: unknown): value is { images: Entry[] } =>
  isRecord(value) && Array.isArray(value.images) && value.images.every(isEntry);

/**
 * Sets `image` on each model that an entry names. An alias of a device file
 * takes the photo of its file where no entry names it: an alias is verified
 * to be the same product. A candidate alias takes nothing.
 *
 * Throws on an unknown SKU or a SKU that two entries name.
 */
export async function attachImages(devices: Device[]): Promise<void> {
  const { images } = await readJson(path, isFile);
  const bySku = new Map(devices.map((d) => [d.sku, d]));
  const named = new Set<string>();
  for (const { skus, ...image } of images) {
    for (const sku of skus) {
      const device = bySku.get(sku);
      if (device === undefined) throw new Error(`content/images.json: no model ${sku}`);
      if (named.has(sku)) throw new Error(`content/images.json: ${sku} is in two entries`);
      named.add(sku);
      device.image = image;
    }
  }
  for (const device of devices) {
    if (device.image === undefined) continue;
    for (const alias of device.aliases ?? []) {
      const other = bySku.get(alias);
      if (other !== undefined && other.image === undefined) other.image = device.image;
    }
  }
}
