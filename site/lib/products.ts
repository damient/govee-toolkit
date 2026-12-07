import { codeBlock, highlight } from "./code.ts";
import { deskHtml } from "./desk.ts";
import { fill } from "./html.ts";
import { cardIcons } from "./icons.ts";
import type { Locale, T } from "./locales.ts";
import { studioData } from "./seo.ts";
import { tabList } from "./tabs.ts";
import type { Source } from "./types.ts";

export function productSources(t: T, locale: Locale): Source[] {
  const parts = (template: string) =>
    fill(template, { ...cardIcons(), sdk_tabs: sdkTabs(t("docs.copy"), t("ref.language")), dmx_desk: deskHtml(t) });
  return [
    { src: "home.html", url: "", nav: "home", title: null, render: parts },
    {
      src: "studio.html",
      url: "studio/",
      nav: "studio",
      title: t("pstudio.page_title"),
      render: parts,
      trail: [["Studio", "studio/"]],
      description: t("pstudio.description"),
      jsonld: [studioData(locale)],
    },
    {
      src: "dmx.html",
      url: "dmx/",
      nav: "dmx",
      title: t("pdmx.page_title"),
      render: parts,
      trail: [[t("home3.dmx_name"), "dmx/"]],
      description: t("pdmx.description"),
    },
    {
      src: "sdk.html",
      url: "sdk/",
      nav: "developers",
      title: t("psdk.page_title"),
      render: parts,
      trail: [[t("nav.developers"), "sdk/"]],
      description: t("psdk.description"),
    },
  ];
}

const SNIPPETS: [label: string, language: string, install: string, code: string][] = [
  ["Python", "python", "pip install govee-toolkit", `from govee_toolkit import Govee

govee = await Govee.start()
devices = await govee.devices()
await devices.power(True)`],
  ["Node.js", "javascript", "npm install govee-toolkit", `import { Govee } from "govee-toolkit"

const govee = await Govee.start()
const devices = await govee.devices()
await devices.power(true)`],
  ["Rust", "rust", "cargo add govee-toolkit", `use govee_toolkit::{Config, Filter, Govee};

let govee = Govee::start(Config::load()?).await?;
let devices = govee.devices(Filter::all(), None).await?;
devices.power(true).await;`],
  ["CLI", "bash", "cargo install govee-toolkit-cli", `govee scan
govee on DEVICE
govee color DEVICE "#ff3d00"`],
];

function sdkTabs(copy: string, listLabel: string): string {
  const panes = SNIPPETS.map(([label, language, install, code]): [string, string] => [
    label,
    codeBlock(`<span class="prompt">$</span> ${install}`, install, copy) + codeBlock(highlight(code, language), code, copy),
  ]);
  return tabList("sdk", listLabel, "sdk", panes, "sdk-code");
}
