# Website

The site published at <https://gvetk.com>.

Plain HTML, CSS and TypeScript. No framework. A build script assembles the
pages so that the header, the footer and the device tables exist once.

## Layout

| Path | What it holds |
| ---- | ------------- |
| `src/layout.html` | The shell of every page. |
| `src/pages/*.html` | The hand-written pages: home, devices, add a device and the LAN Control list. |
| `content/reference.json` | One entry per command, with an example in each language. It feeds the reference page and the "What you can send" section of every model page. |
| `src/assets/css/*.css` | The stylesheet. `site.css` imports the rest. |
| `src/assets/ts/*.ts` | The browser script. `site.ts` wires the rest to the page. |
| `src/assets/` | The fonts and the images. |
| `lib/*.ts` | The renderers the build calls. `config.ts` holds the address of the site, and `types.ts` the shape of the catalog and of the reference. |
| `content/docs/*.md` | The documentation pages. One file, one page. |
| `content/i18n/<lang>.json` | The strings of the layout, of the hand-written pages and of the renderers, one file per language. A template names a string as `{{t:key}}`. |
| `content/<lang>/` | The documentation pages, the FAQ and the reference text of one language other than English. |
| `content/blog/*.md` | The posts of the blog. One file, one post. See "Write a blog post". |
| `content/blog/media.json` | The size and the languages of each image of a post, which `mds.gvetk.com` serves. |
| `content/faq.md` | The FAQ page. Each `##` heading is a question, and `<!-- menu: Label -->` at its end names it in the menu on the left. The page carries the `FAQPage` JSON-LD block. |
| `public/` | Anything that must land at the root of the site, such as `CNAME`. |
| `build.ts` | The build. |
| `tools/og.py` | Draws the social preview image and the touch icon. It writes `tools/og.svg` and both PNGs. |
| `tools/banner.py` | Draws the README banner. It writes `tools/banner.svg` and `docs/assets/banner.png`. |
| `dist/` | The output. It is not committed. |

## Build

The build needs Node 26 or later. The devices page reads
`../dist/catalog.json`, which `xtask` generates from `devices/*.yaml` and
`devices/listed/*.yaml`, and `../docs/lan-supported-devices.json` for the
categories. The reference page reads `../dist/api.json`, which
`xtask api` extracts from the code of each language. Generate the two files
first:

```bash
npm run catalog
npm run api
npm install
npm run build
```

Then `npm run dev` to work on it:

```bash
npm run dev     # http://localhost:8787
```

It serves `dist/` and rebuilds on every change under `src/` and `content/`,
and on a new `../dist/catalog.json`, `../dist/api.json` or
`../docs/lan-supported-devices.json`. An open page follows the rebuild: a
change to a stylesheet replaces the styles in place, and any other change
reloads the page. A change to `build.ts` or `lib/` restarts the process,
because Node keeps an imported module in memory. `PORT` selects another port.
`npm run serve` serves without the watch.

The reload script is added by the server when it sends a page. `dist/` stays
the site that ships.

## Languages

English sits at the root of the site. `fr`, `de`, `es` and `it` sit under
`/fr/`, `/de/`, `/es/` and `/it/`, and `LOCALES` in `lib/locales.ts` lists
them. A model page exists in every language, and each language version is
in the sitemap and the `hreflang` links. The names and the values of a model
come from the device files, in English.

- A string of the layout, of a page under `src/pages/` or of a renderer lives
  in `content/i18n/en.json`. Each language holds the same keys. A key that a
  language lacks takes the English text.
- A documentation page of a language is `content/<lang>/docs/<file>.md`, with
  the `slug` and the `order` of the English page. The FAQ is
  `content/<lang>/faq.md`. `content/<lang>/reference.json` holds the text of
  the reference: `intro`, a title per group id and a `summary` and `detail` per
  entry id, with an `action` title and summary where the English entry draws a
  block on the model pages. A language that lacks a page does not carry it.
- A `##` heading of a translated page ends with `{#id}`, the anchor of the
  English heading. A link to `#id` then works in every language.
- The build points a link at the page of the same language where that page
  exists, and at the English page otherwise. Each page carries a `hreflang`
  link to each language that carries it, and the sitemap lists them.
- The English home page sends a visitor who arrives from another site to the
  home page of their language: the language that the language menu stored, or
  else the first browser language the site carries. English in that list stops
  the search. A link inside the site never moves the reader.

Each translated file records the git blob id of the English file it follows:
`source:` in the front matter, `$source` in a JSON file. `npm run translations`
lists a file whose English file changed since, a missing file and a missing
string, with the `git diff` that shows the change. Translate the change, then
stamp the file:

```bash
node translations.ts --stamp content/fr/docs/start.md
```

## Write a documentation page

Add a Markdown file under `content/docs/`. The front matter carries the title,
the address and the position in the menu:

```markdown
---
title: Modes
slug: modes
order: 4
description: One sentence. It becomes the page description.
---
```

The menu, the "on this page" list and the anchors are generated. `{{base}}`
inside a page becomes the base path of the site, and `{{repo}}` the address of
the repository.

## Write a blog post

Add a Markdown file under `content/blog/`. The file name is the address of the
post, in every language: `content/blog/control-lights-mac.md` is
`/blog/control-lights-mac/`.

```markdown
---
title: How to control Govee lights on a Mac
description: One sentence. It becomes the page description and the text of the card.
summary: The answer in two or three sentences. It shows above the text, under "In short".
date: 2026-12-13
updated: 2026-12-20
category: guides
tags: macos, studio
image: studio:home
image_alt: The home screen of Studio
cta: studio
draft: true
---
```

| Field | What it does |
| ----- | ------------ |
| `category` | One id. `blog.cat.<id>` and `blog.cat.<id>_text` in `content/i18n/*.json` give its name and its lede. |
| `tags` | Ids, separated by commas. `blog.tag.<id>` gives the name of each. A tag page carries `noindex`. |
| `image` | The cover: the card, the head of the post and the link preview. Optional. |
| `cta` | The block that closes the post: `studio`, `sdk` or `dmx`. Optional. |
| `updated` | The date of the last real change. Optional. |
| `draft` | `true` shows the post in `npm run dev` only, with a banner. The build leaves it out. A draft can leave `date` out: it shows the day of the build. |

An unknown category or tag fails the build.

An image alone in its paragraph becomes a figure that opens in the lightbox.
The title of the Markdown image is the caption:

```markdown
![The panel of a light](studio:panel "The panel opens on the scene of the light")
![The menu bar panel](menu-bar-panel-dark.jpg)
```

- `studio:<shot>` is a screenshot of Studio from the repository, in the
  language of the page. A post shows the dark theme of a screenshot in both
  themes of the site.
- Any other name is an image of the post. It lives on `mds.gvetk.com`, not
  in git. `content/blog/media.json` records its size and its languages, so
  the build needs no download. A copy under `<lang>/` wins in that language.
- A draft reads its images from `site/.blog-media/<slug>/`, which git
  ignores. `npm run dev` serves them. The published site reads
  `content/blog/media.json` only: publish the images before the post.

A missing image fails the build. Each `##` heading that ends with `?` becomes
a question of the `FAQPage` block, where the post asks two or more. Each post
carries a `BlogPosting` block, and each language has an RSS feed at
`blog/feed.xml`.

A translation is `content/<lang>/blog/<file>.md`. It writes `title`,
`description`, `summary` and `image_alt`, and takes every other field from
the English file. A language that lacks a post lists the English post, marked
"In English". `npm run translations` asks for the translations of a post once
it is no longer a draft.

## A state badge in a heading

A heading can end with a badge, which the install page uses:

```markdown
## Command line <span class="state ok">Available</span>
```

The anchor and the "on this page" list take what stands before the HTML, so
the heading above is reachable at `#command-line` and reads `Command line` in
the menu.

## Add a reference entry

`content/reference.json` holds the groups, and each group holds the entries.
One entry carries a title, a summary, an optional detail, the methods it
shows and one example per language:

```json
{
  "id": "power",
  "title": "power",
  "summary": "Turn the device on or off.",
  "api": ["DeviceHandle::power"],
  "cli": ["govee on", "govee off"],
  "examples": {
    "cli": "govee on DEVICE",
    "rust": "device.power(true).await?;",
    "python": "await device.power(True)",
    "node": "await device.power(true)"
  }
}
```

`api` names the Rust methods of the entry, and `cli` the commands, as
`dist/api.json` names them. Each language tab then carries one table for each
method that takes a parameter: the name, the type, required or optional, and
the default. Python and Node.js show the methods that `dist/api.json` lists
under `surfaces` for each Rust method. A name that `dist/api.json` does not
hold fails the build.

The menu, the anchors and the language tabs are generated. A language the
build marks as planned carries a dot and a note, so a reader never takes a
shape for a release. Leave a language out and its tab does not appear.

## One entry on a model page

A model page names the same entries under "What you can send". The entry
reaches a device file through `roles:`, and `action:` says how the model page
renders it:

```json
{
  "id": "brightness",
  "title": "brightness",
  "roles": ["brightness"],
  "args": { "level": "brightness" },
  "values": { "level": 40 },
  "action": { "order": 20, "title": "Set the brightness" },
  "examples": { "cli": "govee brightness DEVICE {level}" }
}
```

| Field | What it does |
| ----- | ------------ |
| `roles` | The device-file roles that serve the entry. A model page shows the entry where it serves one of them. An entry without `roles` stays on the reference page. |
| `action.order` | Where the block sits on a model page. |
| `action.title` | The heading a model page uses, which is a sentence and not a command name. |
| `action.summary` | One line under that heading. Optional. |
| `action.segments` | Adds the zone count and the native resolution of the unit. |
| `args` | A placeholder, and the argument role that bounds it. A model page lists the range and puts a value inside it in the example. |
| `values` | The value each placeholder takes where nothing bounds it. The reference page always takes these. |

An example fills every `{name}` from `values`, and a name that neither
`values` nor the model supplies is left alone: a Rust format string survives.

An `adds` block joins the example of the entry, and carries the languages it
applies to. Its `needs` names what the model must satisfy: a role it serves,
or `native_pixels`, which says the unit renders more LEDs than it has zones.
The reference page satisfies every name, so it shows every block.

```json
"adds": [
  { "needs": ["segment_color_masked"], "examples": { "cli": "govee segment DEVICE --zones 0,1,2 \"#ff3d00\"" } }
]
```

## The top bar

The links are `Studio`, `DMX`, `Developers`, `Supported lights` and
`Blog`. The FAQ sits in the footer, under `Resources`. The install page and
the reference page both sit inside the documentation, so the top bar marks
`Developers` while a reader is on either one.

The site starts in the dark theme and ignores the system setting. The button
switches to the light theme, and the choice goes into `sessionStorage`: it
follows the reader from page to page and ends with the tab. The next visit
starts dark again.

Under 820 px the links fold into a panel that opens from a button on the
right, and the theme control moves into that panel. Every rule of the folded
state is scoped to `[data-menu]`, an attribute that JavaScript sets: with
JavaScript blocked the links stay on the page.

## What a machine reads

`build.ts` writes `robots.txt` and `sitemap.xml`, and every page carries a
canonical address, an Open Graph block and a JSON-LD block. The absolute form
comes from `SITE_URL` in `lib/config.ts`, and the domain is also in
`public/CNAME`. Change both together.

The 404 page carries `noindex` and stays out of the sitemap.

## The fonts and the images

The two faces are served from this origin, under `src/assets/fonts/`. They
carry the latin subset, which is the range the site writes in. IBM Plex is
under the SIL Open Font License and the text sits beside the files.

`tools/og.py` draws the social preview image and the touch icon. It writes
`tools/og.svg` from the fonts under `src/assets/fonts/`, as outlines, so the
card needs no font installed. It then writes both PNGs:

```bash
python3 tools/og.py
```

Edit `tools/og.py`, not `tools/og.svg`: the next run overwrites the SVG.

`tools/banner.py` draws the banner at the top of the repository README. It uses
the same helpers and writes `tools/banner.svg` and `docs/assets/banner.png`:

```bash
python3 tools/banner.py
```

## The stylesheet and the script

Both are written as several files and bundled into one.
`src/assets/css/site.css` imports the parts, in cascade order, and
`src/assets/ts/site.ts` imports the modules it wires to the page. `npm run
build` resolves each entry with esbuild and minifies the result.

The stylesheet is then inlined into every page: the whole site is one small
file, and an external one costs a round trip before the first paint. The
script stays a file — it is deferred, and a second page reads it from the
cache. Neither source directory is copied into `dist/`.

## Linters

```bash
npm run qa         # the catalog, the build, the four linters, the file length
```

`npm run qa` is `tools/qa-site.sh`, which mirrors
`.github/workflows/pages.yml` and prints a pass/fail summary. To run the
linters alone:

```bash
npm run build      # the HTML linter reads dist/
npm run lint       # all four
```

| Command | Tool | What it reads |
| ------- | ---- | ------------- |
| `npm run lint:types` | tsc | `build.ts` and `lib/`, then `src/assets/ts/` |
| `npm run lint:js` | oxlint, with the rules that read the types | `build.ts`, `lib/` and `src/assets/ts/` |
| `npm run lint:css` | stylelint | `src/assets/css/` |
| `npm run lint:html` | html-validate | `dist/`, after a build |

The HTML linter reads the output and not the sources: a page under `src/`
holds `{{title}}` and the rest, which is not valid HTML. It reads the
generated pages too, which is where a broken table or a missing label shows
up first.

Each configuration file carries the rules the repository turns off:
`.oxlintrc.json`, `.stylelintrc.json` and `.htmlvalidate.json`.

## TypeScript

Node runs `build.ts` and `lib/` as they are: it removes the types and checks
nothing. esbuild does the same for `src/assets/ts/`. `npm run lint:types` is
the one step that checks the types, and CI runs it through `npm run lint`.

Two `tsconfig.json` files hold the two targets. The one at the root reads the
Node types, and the one under `src/assets/ts/` reads the DOM. A browser module
cannot import `node:fs`, and the build cannot touch `document`.

Because Node removes the types without a compiler, a source file must follow
two rules. `erasableSyntaxOnly` enforces both:

- An import names the file with its `.ts` extension.
- Use no syntax that emits code: no `enum`, no `namespace`, and no parameter
  property in a constructor. A site source
file stays under 300 lines, which `tools/check-file-length.sh` enforces.

## Rules the site follows

- Nothing about a device is written here. The devices page is generated from
  the device files, and a fact the YAML does not carry does not reach the site.
  A model of `devices/listed/` gets a page too, marked untested.
- A mode that nobody probed shows `?`, never `none`.
- The site states what works today. Planned work is marked as planned.
- The copy writes for a reader, in the positive form. A limit of a mode
  stays on the documentation page that owns it. See `AGENTS.md`.
- No measured number is invented. A latency or a zone count reaches the site
  from a device file or it does not reach it.
