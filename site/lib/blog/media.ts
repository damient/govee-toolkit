// The images of a post. A post names an image by a short form, and the build
// finds the file of the language and of each theme.
//
// The screenshots of Studio live in the repository. The other images of a post
// live on mds.gvetk.com, and `content/blog/media.json` records their size. A
// draft reads them from `site/.blog-media/`, which git ignores, until they are
// published.

import { existsSync, readFileSync } from "node:fs";
import { cp } from "node:fs/promises";
import { join } from "node:path";
import { MDS_URL, SITE_URL, base, root } from "../config.ts";
import { escapeAttr, escapeHtml } from "../html.ts";
import { isRecord } from "../json.ts";
import { imageSize } from "./size.ts";

/** One image, with its size in pixels. */
export interface Media {
  /** A path from the site root, or an absolute address on mds.gvetk.com. */
  src: string;
  width: number;
  height: number;
}

/** The size of one published image, and where its copies are. */
interface Entry {
  width: number;
  height: number;
  /** The languages that have a copy under `<lang>/`. */
  langs?: string[];
  /** Set where one copy at the root of the post serves every other language. */
  shared?: boolean;
}

const ASSETS = join(root, "src/assets");
const LOCAL = join(root, ".blog-media");
export const MANIFEST = join(root, "content/blog/media.json");

// The published site reads the manifest only: an image that is not on
// mds.gvetk.com fails the build there.
const useLocal = process.argv.includes("--dev");

type Manifest = Record<string, Record<string, Entry>>;

let manifest: Manifest | undefined;

const isSize = (value: unknown): value is number => Number.isInteger(value) && Number(value) > 0;

function isEntry(value: unknown): value is Entry {
  if (!isRecord(value)) return false;
  const { width, height, langs, shared } = value;
  return isSize(width) && isSize(height)
    && (langs === undefined || (Array.isArray(langs) && langs.every((l) => typeof l === "string")))
    && (shared === undefined || typeof shared === "boolean");
}

const isManifest = (value: unknown): value is Manifest =>
  isRecord(value) && Object.values(value).every((post) => isRecord(post) && Object.values(post).every((entry) => isEntry(entry)));

function published(slug: string, file: string): Entry | undefined {
  if (manifest === undefined) {
    const raw: unknown = existsSync(MANIFEST) ? JSON.parse(readFileSync(MANIFEST, "utf8")) : {};
    if (!isManifest(raw)) throw new Error("content/blog/media.json: not a map of post, file and size");
    manifest = raw;
  }
  return manifest[slug]?.[file];
}

/** Reads the manifest again: `npm run dev` rebuilds after a change to it. */
export function forgetManifest(): void {
  manifest = undefined;
}

/**
 * Finds the image that `ref` names, for the post `slug` in the language `lang`.
 *
 * - `studio:<shot>` is a screenshot of Studio, in the language of the page.
 * - Any other name is an image of the post. A copy under `<lang>/` wins for
 *   that language. A published image wins over a local one.
 *
 * A post shows the dark theme of a screenshot in both themes of the site.
 * Throws when the image is missing: a broken image fails the build.
 */
export function resolve(ref: string, slug: string, lang: string): Media {
  const shot = /^studio:([\w-]+)$/u.exec(ref)?.[1];
  const found = shot === undefined ? postImage(ref, slug, lang) : studioShot(shot, lang);
  if (found === null) {
    const where = useLocal ? "content/blog/media.json or site/.blog-media/" : "content/blog/media.json (publish it to mds first)";
    throw new Error(`blog/${slug}: no image ${ref} in ${where}`);
  }
  return found;
}

function studioShot(shot: string, lang: string): Media | null {
  const path = [lang, "en"]
    .map((l) => `img/studio/${l}/govee-toolkit-studio-${shot}-dark.jpg`)
    .find((p) => existsSync(join(ASSETS, p)));
  return path === undefined ? null : measure(join(ASSETS, path), `${base}assets/${path}`);
}

function postImage(file: string, slug: string, lang: string): Media | null {
  const entry = published(slug, file);
  if (entry !== undefined) {
    const at = entry.langs?.includes(lang) === true ? `${lang}/${file}` : entry.shared === true ? file : null;
    if (at !== null) return { src: `${MDS_URL}/blog/${slug}/${at}`, width: entry.width, height: entry.height };
  }
  if (!useLocal) return null;
  const at = [`${slug}/${lang}/${file}`, `${slug}/${file}`].find((p) => existsSync(join(LOCAL, p)));
  return at === undefined ? null : measure(join(LOCAL, at), `${base}blog-media/${at}`);
}

function measure(file: string, src: string): Media {
  const size = imageSize(file);
  if (size === null) throw new Error(`${file}: not a JPEG, PNG or WebP file`);
  return { src, ...size };
}

/** Copies the local images of the drafts into the site, for `npm run dev`. */
export async function copyLocalMedia(out: string): Promise<void> {
  if (useLocal && existsSync(LOCAL)) {
    await cp(LOCAL, join(out, "blog-media"), { recursive: true, filter: (path) => !path.endsWith(".DS_Store") });
  }
}

export const absoluteUrl = (media: Media): string => (media.src.startsWith("https://") ? media.src : `${SITE_URL}${media.src}`);

/** `attrs` goes into the `<img>` as written. */
export const img = (media: Media, alt: string, attrs = 'loading="lazy" decoding="async"'): string =>
  `<img src="${escapeAttr(media.src)}" width="${media.width}" height="${media.height}" alt="${escapeAttr(alt)}" ${attrs}>`;

/** An image of the text: it opens in the lightbox, and the title of the Markdown image is the caption. */
export function figure(media: Media, alt: string, caption: string): string {
  const under = caption === "" ? "" : `<figcaption>${escapeHtml(caption)}</figcaption>`;
  return `<figure class="post-figure"><a href="${escapeAttr(media.src)}" data-shot>${img(media, alt)}</a>${under}</figure>`;
}
