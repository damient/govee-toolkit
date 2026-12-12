// Progressive enhancement only: every page works with this file blocked.

import { cardsFilter, skuCopy } from "./cards.ts";
import { choices } from "./choices.ts";
import { copy } from "./copy.ts";
import { desk } from "./desk.ts";
import { personalities } from "./dmx.ts";
import { glow, halo } from "./halo.ts";
import { dots } from "./dots.ts";
import { gallery } from "./gallery.ts";
import { platforms } from "./platforms.ts";
import { docSelect, langMenu, menu } from "./menu.ts";
import { spy } from "./spy.ts";
import { stats } from "./stats.ts";
import { tabs } from "./tabs.ts";
import { theme } from "./theme.ts";
import { topbar } from "./topbar.ts";
import { video } from "./video.ts";

// An element of another type than the module expects is skipped.
const wire = <E extends Element>(selector: string, type: new () => E, setup: (element: E) => void): void => {
  for (const element of document.querySelectorAll(selector)) {
    if (element instanceof type) setup(element);
  }
};

stats();
wire("[data-desk]", HTMLElement, desk);
wire("[data-topbar]", HTMLElement, topbar);
wire("[data-dots]", HTMLElement, dots);
wire("[data-copy]", HTMLButtonElement, copy);
wire("[data-cards-filter]", HTMLInputElement, cardsFilter);
wire("[data-cards]", HTMLElement, skuCopy);
wire("[data-doc-select]", HTMLDetailsElement, docSelect);
wire("[data-lang-menu]", HTMLDetailsElement, langMenu);
wire("[data-theme-toggle]", HTMLButtonElement, theme);
wire("[data-menu-toggle]", HTMLButtonElement, menu);
wire("[data-spy]", HTMLElement, spy);
wire("[data-dmx]", HTMLElement, personalities);
wire("[data-get]", HTMLElement, platforms);
wire("[data-halo]", HTMLElement, halo);
wire(".btn", HTMLElement, glow);
wire("[data-video]", HTMLAnchorElement, video);
wire("[data-gallery]", HTMLElement, gallery);
tabs();
choices();
