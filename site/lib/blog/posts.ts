// The posts of the blog: one Markdown file under `content/blog/`, one post.
// A translation is `content/<lang>/blog/<file>.md`, and it takes from the
// English file every field that is not text.

import { existsSync } from "node:fs";
import { readFile, readdir } from "node:fs/promises";
import { join } from "node:path";
import { type Section, frontMatter, plainText, renderDoc, sections } from "../content.ts";
import { ENGLISH, type Locale, type T, contentDir, strings } from "../locales.ts";
import { type Media, figure, resolve } from "./media.ts";

// A translation writes `title`, `description`, `summary` and `image_alt`. Every
// other field comes from the English file.

/** The calls to action that a post can close with. Each one has `blog.cta.<id>_*` strings. */
export const CTAS = ["studio", "sdk", "dmx"] as const;

/** One post in one language. */
export interface Post {
  slug: string;
  /** The Markdown file. */
  path: string;
  /** The language of the text. */
  lang: Locale;
  title: string;
  description: string;
  /** The answer in two or three sentences, shown above the text. */
  summary: string;
  /** `YYYY-MM-DD`. */
  date: string;
  updated?: string;
  category: string;
  tags: string[];
  /** The `image` of the English file. Each language resolves it, so a screenshot shows that language. */
  coverRef?: string;
  cover?: Media;
  coverAlt: string;
  cta?: string;
  /** Set on a post that `npm run dev` shows and the published site leaves out. */
  draft: boolean;
  /** The reading time in minutes. */
  minutes: number;
  html: string;
  /** The `##` headings that are questions, with their answers. */
  questions: Section[];
}

// `npm run dev` shows the drafts, so that a draft can be read on the page.
const showDrafts = process.argv.includes("--dev");

const DATE = /^\d{4}-\d{2}-\d{2}$/u;

/** The posts that `locale` carries, and the English posts, newest first. */
export async function readPosts(locale: Locale): Promise<{ own: Post[]; english: Post[] }> {
  const english = await readLanguage(ENGLISH, new Map());
  if (locale.id === ENGLISH.id) return { own: english, english };
  const sources = new Map(english.map((post) => [post.slug, post]));
  return { own: await readLanguage(locale, sources), english };
}

async function readLanguage(locale: Locale, sources: Map<string, Post>): Promise<Post[]> {
  const dir = join(contentDir(locale), "blog");
  if (!existsSync(dir)) return [];
  const files = (await readdir(dir)).filter((file) => file.endsWith(".md"));
  const t = strings(locale);
  const posts = await Promise.all(files.map(async (file) => {
    const slug = file.replace(/\.md$/u, "");
    const source = sources.get(slug);
    // A translation of a post that the build leaves out is left out too.
    if (locale.id !== ENGLISH.id && source === undefined) return null;
    const path = join(dir, file);
    const raw = await readFile(path, "utf8");
    // The published site does not render a draft: its images can still be local.
    if (!showDrafts && source === undefined && frontMatter(raw).meta.draft === "true") return null;
    return readPost(path, slug, raw, locale, t, source);
  }));
  return posts
    .filter((post): post is Post => post !== null && (showDrafts || !post.draft))
    .toSorted((a, b) => b.date.localeCompare(a.date) || a.slug.localeCompare(b.slug));
}

function readPost(path: string, slug: string, raw: string, locale: Locale, t: T, source: Post | undefined): Post {
  const own = frontMatter(raw).meta;
  const where = path.slice(path.indexOf("content/"));
  const need = (key: string): string => {
    const value = own[key] ?? "";
    if (value === "") throw new Error(`${where}: no \`${key}\` in the front matter`);
    return value;
  };
  const doc = renderDoc(path, raw, t);
  const base = source ?? englishFields(where, own, t);
  const cover = base.coverRef === undefined ? undefined : resolve(base.coverRef, slug, locale.id);
  const html = figures(doc.html, slug, locale.id);
  return {
    ...base,
    slug,
    path,
    lang: locale,
    title: need("title"),
    description: need("description"),
    summary: need("summary"),
    coverAlt: cover === undefined ? "" : need("image_alt"),
    ...(cover === undefined ? {} : { cover }),
    minutes: Math.max(1, Math.round(plainText(html).split(" ").length / 220)),
    html,
    questions: sections(doc).filter((section) => section.title.trim().endsWith("?")),
  };
}

type Shared = Pick<Post, "date" | "updated" | "category" | "tags" | "cta" | "draft" | "coverRef">;

function englishFields(where: string, meta: Record<string, string>, t: T): Shared {
  // A draft takes its date at publication: until then it shows the day of the build.
  const date = meta.date ?? (meta.draft === "true" ? new Date().toISOString().slice(0, 10) : "");
  if (!DATE.test(date)) throw new Error(`${where}: \`date\` must be YYYY-MM-DD`);
  const updated = meta.updated;
  if (updated !== undefined && !DATE.test(updated)) throw new Error(`${where}: \`updated\` must be YYYY-MM-DD`);
  const category = meta.category ?? "";
  if (!t.has(`blog.cat.${category}`)) throw new Error(`${where}: category \`${category}\` has no \`blog.cat.${category}\` string`);
  const tags = (meta.tags ?? "").split(",").map((tag) => tag.trim()).filter((tag) => tag !== "");
  for (const tag of tags) if (!t.has(`blog.tag.${tag}`)) throw new Error(`${where}: tag \`${tag}\` has no \`blog.tag.${tag}\` string`);
  const cta = meta.cta;
  if (cta !== undefined && !(CTAS as readonly string[]).includes(cta)) throw new Error(`${where}: \`cta\` is one of ${CTAS.join(", ")}`);
  const image = meta.image;
  return {
    date,
    category,
    tags,
    draft: meta.draft === "true",
    ...(updated === undefined ? {} : { updated }),
    ...(cta === undefined ? {} : { cta }),
    ...(image === undefined ? {} : { coverRef: image }),
  };
}

const ENTITY: Record<string, string> = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#39;": "'" };
const unescape = (text: string): string => text.replaceAll(/&(?:amp|lt|gt|quot|#39);/gu, (e) => ENTITY[e] ?? e);

/** An image alone in its paragraph becomes a figure. The other images keep their address. */
function figures(html: string, slug: string, lang: string): string {
  return html.replaceAll(
    /<p>\s*<img src="([^"]*)" alt="([^"]*)"(?: title="([^"]*)")?\s*\/?>\s*<\/p>/gu,
    (_all, src: string, alt: string, title: string | undefined) =>
      figure(resolve(unescape(src), slug, lang), unescape(alt), unescape(title ?? "")),
  );
}
