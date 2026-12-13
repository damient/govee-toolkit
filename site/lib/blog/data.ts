// What a machine reads on the blog: the JSON-LD blocks and the RSS feed.

import { SITE_URL, base } from "../config.ts";
import { escapeHtml } from "../html.ts";
import { type Locale, absolute, strings } from "../locales.ts";
import { faqData } from "../seo.ts";
import { absoluteUrl } from "./media.ts";
import type { Post } from "./posts.ts";
import { BLOG, postUrl } from "./view.ts";

type LinkedData = Record<string, unknown>;

const PROJECT = { "@type": "Organization", name: "Govee Toolkit", url: `${SITE_URL}${base}` };

/** One post. The questions of the post become a `FAQPage` block where it asks two or more. */
export function postData(post: Post, locale: Locale): LinkedData[] {
  const t = strings(locale);
  const url = absolute(locale, postUrl(post));
  const article: LinkedData = {
    "@context": "https://schema.org",
    "@type": "BlogPosting",
    headline: post.title,
    description: post.description,
    abstract: post.summary,
    url,
    mainEntityOfPage: url,
    inLanguage: post.lang.id,
    datePublished: post.date,
    dateModified: post.updated ?? post.date,
    author: PROJECT,
    publisher: PROJECT,
    articleSection: t(`blog.cat.${post.category}`),
    keywords: post.tags.map((tag) => t(`blog.tag.${tag}`)).join(", "),
    isPartOf: { "@type": "Blog", name: t("blog.feed_title"), url: absolute(locale, BLOG) },
    ...(post.cover === undefined ? {} : { image: absoluteUrl(post.cover) }),
  };
  return post.questions.length < 2 ? [article] : [article, faqData(post.questions)];
}

/** The blog page: the blog and its posts. */
export function blogData(posts: Post[], locale: Locale): LinkedData {
  const t = strings(locale);
  return {
    "@context": "https://schema.org",
    "@type": "Blog",
    name: t("blog.feed_title"),
    description: t("blog.description"),
    url: absolute(locale, BLOG),
    inLanguage: locale.id,
    publisher: PROJECT,
    blogPost: posts.map((post) => ({
      "@type": "BlogPosting",
      headline: post.title,
      url: absolute(locale, postUrl(post)),
      datePublished: post.date,
      inLanguage: post.lang.id,
    })),
  };
}

export const FEED = `${BLOG}feed.xml`;

/** The RSS feed of one language: the posts that the language carries. */
export function feedXml(posts: Post[], locale: Locale): string {
  const t = strings(locale);
  const items = posts.map((post) => {
    const url = absolute(locale, postUrl(post));
    const date = new Date(`${post.date}T00:00:00Z`).toUTCString();
    return `    <item>
      <title>${escapeHtml(post.title)}</title>
      <link>${escapeHtml(url)}</link>
      <guid isPermaLink="true">${escapeHtml(url)}</guid>
      <pubDate>${date}</pubDate>
      <category>${escapeHtml(t(`blog.cat.${post.category}`))}</category>
      <description>${escapeHtml(post.description)}</description>
    </item>`;
  }).join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">
  <channel>
    <title>${escapeHtml(t("blog.feed_title"))}</title>
    <link>${escapeHtml(absolute(locale, BLOG))}</link>
    <atom:link href="${escapeHtml(absolute(locale, FEED))}" rel="self" type="application/rss+xml"/>
    <description>${escapeHtml(t("blog.description"))}</description>
    <language>${locale.id}</language>
${items}
  </channel>
</rss>
`;
}

/** The `<link>` in the head of a blog page that names the feed. */
export const feedLink = (locale: Locale): string =>
  `<link rel="alternate" type="application/rss+xml" title="${escapeHtml(strings(locale)("blog.feed_title"))}" href="${absolute(locale, FEED)}">`;
