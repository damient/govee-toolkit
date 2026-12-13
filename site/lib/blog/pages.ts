// The pages of the blog in one language: the list, a page per category and
// per tag, and a page per post.

import { join } from "node:path";
import { root } from "../config.ts";
import { crumbs } from "../crumbs.ts";
import type { Draft } from "../emit.ts";
import { type Locale, type T, contentDir, strings } from "../locales.ts";
import { breadcrumb, collectionData } from "../seo.ts";
import type { Crumb } from "../types.ts";
import { FEED, blogData, feedLink, feedXml, postData } from "./data.ts";
import { absoluteUrl } from "./media.ts";
import { type Post, readPosts } from "./posts.ts";
import { BLOG, categoryNav, categoryUrl, listPage, postPage, postUrl, tagUrl } from "./view.ts";

/** What every page of the blog in one language reads. */
interface Context {
  locale: Locale;
  t: T;
  /** Every post, in the language where it exists and in English otherwise. */
  listed: Post[];
  categories: string[];
  head: string;
  blog: Crumb;
}

interface List {
  url: string;
  title: string;
  lede: string;
  trail: Crumb[];
  posts: Post[];
  current: string | null;
  noindex?: boolean;
}

/** The pages of the blog in `locale`, and its RSS feed. */
export async function blogPages(locale: Locale): Promise<{ pages: Draft[]; feed: string }> {
  const t = strings(locale);
  const { own, english } = await readPosts(locale);
  const mine = new Map(own.map((post) => [post.slug, post]));
  // A post that the language does not carry yet shows in English.
  const listed = english.map((post) => mine.get(post.slug) ?? post);
  const ids = (pick: (post: Post) => string[]): string[] =>
    [...new Set(listed.flatMap((post) => pick(post)))].toSorted((a, b) => a.localeCompare(b, t.lang));
  const ctx: Context = {
    locale,
    t,
    listed,
    categories: ids((post) => [post.category]),
    head: feedLink(locale),
    blog: [t("blog.title"), BLOG],
  };
  const pages = [
    listDraft(ctx, { url: BLOG, title: t("blog.page_title"), lede: t("blog.lede"), trail: [ctx.blog], posts: listed, current: null }),
    ...ctx.categories.map((id) => categoryDraft(ctx, id)),
    ...ids((post) => post.tags).map((id) => tagDraft(ctx, id)),
    ...own.map((post) => postDraft(ctx, post)),
  ];
  return { pages, feed: feedXml(own.filter((post) => !post.draft), locale) };
}

function listDraft(ctx: Context, o: List): Draft {
  const { locale, t } = ctx;
  return {
    url: o.url,
    nav: "blog",
    title: o.title,
    description: o.lede,
    klass: "is-blog",
    head: ctx.head,
    sources: [join(contentDir(locale), "blog"), join(root, "content/blog")],
    ...(o.noindex === true ? { noindex: true } : {}),
    jsonld: [
      breadcrumb(o.trail, locale),
      o.url === BLOG
        ? blogData(o.posts, locale)
        : collectionData(o.title, locale, o.url, o.posts.map((post): Crumb => [post.title, postUrl(post)])),
    ],
    body: listPage({
      crumbs: o.trail.length > 1 ? crumbs(o.trail, t) : "",
      title: o.title,
      lede: o.lede,
      nav: categoryNav(ctx.categories, o.current, t),
      posts: o.posts,
      t,
      lang: locale.id,
      feed: FEED,
    }),
  };
}

function categoryDraft(ctx: Context, id: string): Draft {
  const name = ctx.t(`blog.cat.${id}`);
  return listDraft(ctx, {
    url: categoryUrl(id),
    title: ctx.t("blog.category_page", { name }),
    lede: ctx.t(`blog.cat.${id}_text`),
    trail: [ctx.blog, [name, categoryUrl(id)]],
    posts: ctx.listed.filter((post) => post.category === id),
    current: id,
  });
}

// A tag page lists what a category page lists too: no index keeps it.
function tagDraft(ctx: Context, id: string): Draft {
  const name = ctx.t(`blog.tag.${id}`);
  return listDraft(ctx, {
    url: tagUrl(id),
    title: ctx.t("blog.tag_page", { name }),
    lede: ctx.t("blog.tag_lede", { name }),
    trail: [ctx.blog, [`#${name}`, tagUrl(id)]],
    posts: ctx.listed.filter((post) => post.tags.includes(id)),
    current: null,
    noindex: true,
  });
}

function postDraft(ctx: Context, post: Post): Draft {
  const { locale, t } = ctx;
  const trail: Crumb[] = [ctx.blog, [t(`blog.cat.${post.category}`), categoryUrl(post.category)], [post.title, postUrl(post)]];
  return {
    url: postUrl(post),
    nav: "blog",
    title: post.title,
    description: post.description,
    klass: "is-post",
    head: ctx.head,
    sources: [post.path, join(root, "content/blog", `${post.slug}.md`)],
    ...(post.draft ? { noindex: true } : {}),
    ...(post.cover === undefined
      ? {}
      : { image: { src: absoluteUrl(post.cover), width: post.cover.width, height: post.cover.height, alt: post.coverAlt } }),
    jsonld: [breadcrumb(trail, locale), ...postData(post, locale)],
    body: postPage(post, related(post, ctx.listed), crumbs(trail, t), t),
  };
}

/** Up to three posts that share the category or a tag, the closest first. */
function related(post: Post, all: Post[]): Post[] {
  const score = (other: Post) =>
    (other.category === post.category ? 2 : 0) + other.tags.filter((tag) => post.tags.includes(tag)).length;
  return all
    .filter((other) => other.slug !== post.slug && score(other) > 0)
    .toSorted((a, b) => score(b) - score(a) || b.date.localeCompare(a.date))
    .slice(0, 3);
}
