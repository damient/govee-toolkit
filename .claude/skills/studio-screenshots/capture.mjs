// Captures the screens of Studio for the Studio page of the site, in each language and each theme.
// Needs `npm run dev:mock` in apps/studio (STUDIO_URL, default http://127.0.0.1:4085/).
// Writes site/src/assets/img/studio/<lang>/govee-toolkit-studio-<shot>-<theme>.jpg (2880x1800) and,
// for each shot except home, a -small.jpg (720x450).

import { mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const STUDIO = process.env.STUDIO_URL ?? "http://127.0.0.1:4085/";
const OUT = process.env.OUT ?? join(ROOT, "site/src/assets/img/studio");
// 1200x750 at 2.4 gives 2880x1800: the text reads larger than at 1440x900.
const VIEW = { width: 1200, height: 750 };
const SCALE = 2.4;
const THEMES = (process.env.THEMES ?? "dark,light").split(",");
const LANGS = (process.env.LANGS ?? "en,fr,de,es,it").split(",");
const ONLY = process.env.SHOTS?.split(",");
const SETTLE = 1500;

const read = (path) => JSON.parse(readFileSync(join(ROOT, path), "utf8"));
const NAMES = read("apps/studio/mock/names.json");

/** The text of Studio for `key` in `lang`, with `{name}` filled. */
function say(lang, key, vars = {}) {
  const text = read(`apps/studio/src/assets/locales/${lang}.json`)[key] ?? read("apps/studio/src/assets/locales/en.json")[key];
  return text.replaceAll(/\{(\w+)\}/g, (all, k) => vars[k] ?? all);
}

/** A name of the fixtures in `lang`, as the mock gives it. */
const named = (lang, name) => (lang === "en" ? name : (NAMES[lang]?.[name] ?? name));

/** Each shot opens a path, then `prepare` puts the screen in the state to capture. */
const SHOTS = [
  { name: "home", path: "/", small: false },
  {
    name: "panel",
    path: "/",
    prepare: async (page, lang) => {
      // The fixture of the lamp plays Sunrise: the panel opens on its scene, with the colors.
      await page.getByRole("button", { name: say(lang, "home.light.open", { name: named(lang, "Desk lamp") }) }).click();
    },
  },
  { name: "library", path: "/library" },
  {
    name: "live",
    path: "/live",
    prepare: async (page, lang) => {
      await page.getByText(say(lang, "dreamview.screen"), { exact: true }).first().click();
    },
  },
  { name: "stage", path: "/stage" },
];

const browser = await chromium.launch();
const shrink = await browser.newPage({ viewport: { width: 720, height: 450 } });

for (const lang of LANGS) {
  const folder = join(OUT, lang);
  mkdirSync(folder, { recursive: true });
  for (const theme of THEMES) {
    const context = await browser.newContext({ viewport: VIEW, deviceScaleFactor: SCALE, colorScheme: theme, locale: lang });
    await context.addInitScript((value) => {
      localStorage.setItem("studio.welcomed", "1");
      localStorage.setItem("studio.theme", value);
    }, theme);
    // The settings of the mock server win over localStorage after the first answer.
    await context.request.put(new URL("/api/settings", STUDIO).href, { data: { theme, language: lang } });
    const page = await context.newPage();
    for (const shot of SHOTS.filter((s) => !ONLY || ONLY.includes(s.name))) {
      await page.goto(new URL(shot.path, STUDIO).href, { waitUntil: "networkidle" });
      await page.waitForTimeout(SETTLE);
      if (shot.prepare) {
        await shot.prepare(page, lang);
        await page.waitForTimeout(SETTLE);
      }
      const file = join(folder, `govee-toolkit-studio-${shot.name}-${theme}.jpg`);
      await page.screenshot({ path: file, type: "jpeg", quality: 82 });
      console.log(file);
      if (shot.small === false) continue;
      const image = (await page.screenshot({ type: "png" })).toString("base64");
      await shrink.setContent(`<style>*{margin:0}img{display:block;width:720px;height:450px}</style><img src="data:image/png;base64,${image}">`);
      const small = join(folder, `govee-toolkit-studio-${shot.name}-${theme}-small.jpg`);
      await shrink.screenshot({ path: small, type: "jpeg", quality: 82 });
      console.log(small);
    }
    await context.close();
  }
}
// The next session of the mock starts in English.
await (await browser.newContext()).request.put(new URL("/api/settings", STUDIO).href, { data: { language: "en", theme: "dark" } });
await browser.close();
