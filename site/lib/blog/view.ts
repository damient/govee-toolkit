// The markup of the blog: the card of a post, the post page and the lists.

import { base } from "../config.ts";
import { escapeAttr, escapeHtml } from "../html.ts";
import type { T } from "../locales.ts";
import { img } from "./media.ts";
import type { Post } from "./posts.ts";

export const BLOG = "blog/";
export const categoryUrl = (id: string): string => `${BLOG}category/${id}/`;
export const tagUrl = (id: string): string => `${BLOG}tag/${id}/`;
export const postUrl = (post: Post): string => `${BLOG}${post.slug}/`;

function day(date: string, t: T): string {
  const text = new Intl.DateTimeFormat(t.lang, { dateStyle: "long", timeZone: "UTC" }).format(new Date(`${date}T00:00:00Z`));
  return `<time datetime="${date}">${escapeHtml(text)}</time>`;
}

/** The date, the date of the last change and the reading time. */
function meta(post: Post, t: T): string {
  const parts = [
    day(post.date, t),
    ...(post.updated === undefined ? [] : [t("blog.updated", { date: day(post.updated, t) })]),
    escapeHtml(t("blog.read", { n: post.minutes })),
  ];
  return `<ul class="post-meta">${parts.map((part) => `<li>${part}</li>`).join("")}</ul>`;
}

const categoryLink = (id: string, t: T): string =>
  `<a class="post-cat" href="${base}${categoryUrl(id)}">${escapeHtml(t(`blog.cat.${id}`))}</a>`;

/** A post in a list. A post in another language than the page carries its `lang`. */
export function card(post: Post, t: T, pageLang: string): string {
  const lang = post.lang.id === pageLang ? "" : ` lang="${post.lang.id}"`;
  const other = lang === "" ? "" : `<span class="post-lang">${escapeHtml(t("blog.english"))}</span>`;
  const cover = post.cover === undefined ? "" : `<a class="post-thumb" href="${base}${postUrl(post)}" tabindex="-1" aria-hidden="true">${img(post.cover, "")}</a>`;
  return `<article class="post-card"${lang}>
        ${cover}
        <div class="post-card-text">
          <p class="eyebrow">${categoryLink(post.category, t)}${other}</p>
          <h2><a href="${base}${postUrl(post)}">${escapeHtml(post.title)}</a></h2>
          <p>${escapeHtml(post.description)}</p>
          ${meta(post, t)}
        </div>
      </article>`;
}

/** The links to the category pages, with the current one marked. */
const chipLink = (url: string, label: string, on: boolean): string =>
  `<li><a class="chip" href="${base}${url}"${on ? ' aria-current="page"' : ""}>${escapeHtml(label)}</a></li>`;

export function categoryNav(ids: string[], current: string | null, t: T): string {
  return `<nav class="blog-cats" aria-label="${escapeAttr(t("blog.categories"))}"><ul>
        ${chipLink(BLOG, t("blog.all"), current === null)}
        ${ids.map((id) => chipLink(categoryUrl(id), t(`blog.cat.${id}`), id === current)).join("\n        ")}
      </ul></nav>`;
}

function tagList(tags: string[], t: T): string {
  if (tags.length === 0) return "";
  const items = tags.map((tag) => `<li><a class="chip" href="${base}${tagUrl(tag)}">#${escapeHtml(t(`blog.tag.${tag}`))}</a></li>`);
  return `<ul class="post-tags" aria-label="${escapeAttr(t("blog.tags"))}">${items.join("")}</ul>`;
}

/** The head of a list page, the posts, and the link to the feed. */
export function listPage(o: { crumbs: string; title: string; lede: string; nav: string; posts: Post[]; t: T; lang: string; feed: string }): string {
  const cards = o.posts.length === 0
    ? `<p class="muted">${escapeHtml(o.t("blog.empty"))}</p>`
    : o.posts.map((post) => card(post, o.t, o.lang)).join("\n      ");
  return `<section class="slab"><div class="shell list blog">
      ${o.crumbs}
      <h1>${escapeHtml(o.title)}</h1>
      <p class="lede">${escapeHtml(o.lede)}</p>
      ${o.nav}
      <div class="post-list">
      ${cards}
      </div>
      <p class="blog-feed"><a href="${base}${o.feed}">${escapeHtml(o.t("blog.feed"))}</a></p>
    </div></section>`;
}

function cta(id: string | undefined, t: T): string {
  if (id === undefined) return "";
  const href = id === "studio" ? "studio/" : id === "dmx" ? "dmx/" : "sdk/";
  return `<div class="post-cta">
          <p class="eyebrow">${escapeHtml(t(`blog.cta.${id}_eyebrow`))}</p>
          <p class="post-cta-title">${escapeHtml(t(`blog.cta.${id}_title`))}</p>
          <p>${escapeHtml(t(`blog.cta.${id}_text`))}</p>
          <a class="btn" href="${base}${href}" data-click="blog:${id}">${escapeHtml(t(`blog.cta.${id}_button`))}</a>
        </div>`;
}

/** One post: the head, the short answer, the text, the tags, the call to action and the posts to read next. */
export function postPage(post: Post, related: Post[], crumbs: string, t: T): string {
  const draft = post.draft ? `<p class="post-draft">${escapeHtml(t("blog.draft"))}</p>` : "";
  const cover = post.cover === undefined
    ? ""
    : `<figure class="post-cover">${img(post.cover, post.coverAlt, 'fetchpriority="high" decoding="async"')}</figure>`;
  const next = related.length === 0 ? "" : `<section class="post-next">
      <h2>${escapeHtml(t("blog.related"))}</h2>
      <div class="post-list">${related.map((other) => card(other, t, post.lang.id)).join("\n")}</div>
    </section>`;
  return `<div class="post-grid">
      <article class="prose post" data-gallery>
        ${crumbs}
        ${draft}
        <p class="eyebrow">${categoryLink(post.category, t)}</p>
        <h1>${escapeHtml(post.title)}</h1>
        ${meta(post, t)}
        ${cover}
        <div class="post-short">
          <p class="eyebrow">${escapeHtml(t("blog.in_short"))}</p>
          <p>${escapeHtml(post.summary)}</p>
        </div>
        ${post.html}
        ${tagList(post.tags, t)}
        ${cta(post.cta, t)}
      </article>
    </div>
    ${next}`;
}
