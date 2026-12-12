import "./shell.css";
import { MAXIMIZE, icon } from "../components/icon/icon.ts";
import { notice } from "../components/notice/notice.ts";
import { type Key, t } from "../core/i18n.ts";
import { currentId, go, listen, pathOf } from "../core/router.ts";
import { viewed } from "../core/stats.ts";

/** A view at the path `/<id>`. */
export interface Route {
  id: string;
  label: Key;
  /**
   * The smallest screen that shows the view. The navigation of a smaller
   * screen leaves it out, and the view says that it needs a larger screen.
   */
  min?: "tablet" | "desktop";
  /** `narrow` centers the content at one width. A view is full width otherwise. */
  width?: "narrow";
  /** The view also shows the paths under `/<id>/`, and reads the rest of the path itself. */
  nested?: boolean;
  /** The page of the navigation that the view belongs to, for a view with no entry of its own. */
  under?: string;
  /** `signal` aborts when the view goes. */
  render(view: HTMLElement, signal: AbortSignal): void;
}

export interface Page extends Route {
  /** The `d` attribute of a 24 × 24 stroked path. */
  icon: string;
  /** A path of the icon that is filled too. */
  solid?: string;
}

/** The phone tab bar holds this many pages. The rest go to "More". */
const TABS = 4;

const MORE_ICON =
  "M4 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M11 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M18 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0";


function label(text: string): HTMLSpanElement {
  const span = document.createElement("span");
  span.textContent = text;
  return span;
}

function link(page: Page): HTMLAnchorElement {
  const a = document.createElement("a");
  a.href = pathOf(page.id);
  a.dataset["page"] = page.id;
  if (page.min) a.dataset["min"] = page.min;
  // The name of the link when the rail hides the labels.
  a.title = t(page.label);
  a.append(icon(page.icon, page.solid), label(t(page.label)));
  return a;
}

function more(pages: Page[]): { button: HTMLButtonElement; menu: HTMLDivElement } {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "more";
  button.setAttribute("aria-expanded", "false");
  button.append(icon(MORE_ICON), label(t("nav.more")));
  const menu = document.createElement("div");
  menu.className = "more-menu";
  menu.hidden = true;
  menu.append(...pages.map((page) => link(page)));
  const toggle = (open: boolean): void => {
    menu.hidden = !open;
    button.setAttribute("aria-expanded", String(open));
  };
  button.addEventListener("click", () => {
    toggle(Boolean(menu.hidden));
  });
  menu.addEventListener("click", () => {
    toggle(false);
  });
  return { button, menu };
}

/** The note that replaces a view on a screen smaller than `min`. CSS shows it. */
function tooSmall(min: NonNullable<Route["min"]>): HTMLElement {
  const note = notice({ icon: MAXIMIZE, title: t("small.title"), body: t(min === "tablet" ? "small.tablet" : "small.desktop") });
  note.classList.add("too-small");
  return note;
}

function clear(view: HTMLElement, route: Route): void {
  view.replaceChildren();
  view.className = route.width === "narrow" ? "view narrow" : "view";
  view.scrollTop = 0;
  view.setAttribute("aria-label", t(route.label));
  document.title = route.id === "home" ? "Govee Toolkit Studio" : `${t(route.label)} · Studio`;
  if (route.min) {
    view.dataset["min"] = route.min;
    view.append(tooSmall(route.min));
  } else {
    delete view.dataset["min"];
  }
}

/**
 * `bottom` goes at the foot of the side rail. `hidden` are views with no entry in the
 * navigation. Call the function that it returns after a change of language.
 */
export function mount(nav: HTMLElement, view: HTMLElement, top: Page[], bottom: Page[], hidden: Route[] = []): () => void {
  const pages = [...top, ...bottom];
  const routes: Route[] = [...pages, ...hidden];

  const draw = (): void => {
    nav.setAttribute("aria-label", t("nav.main"));
    const spacer = document.createElement("div");
    spacer.className = "spacer";
    const links = pages.map((page) => link(page));
    for (const a of links.slice(TABS)) a.classList.add("overflow");
    nav.replaceChildren(...links.slice(0, top.length), spacer, ...links.slice(top.length));
    if (pages.length > TABS) {
      const { button, menu } = more(pages.slice(TABS).filter((page) => page.min === undefined));
      nav.append(button, menu);
    }
  };

  let shown = new AbortController();
  const show = (): void => {
    const id = currentId();
    const page = routes.find((p) => p.id === id) ?? routes.find((p) => p.nested === true && id.startsWith(`${p.id}/`));
    if (!page) {
      go(pathOf("home"), true);
      return;
    }
    for (const a of nav.querySelectorAll<HTMLAnchorElement>("a")) {
      if (a.dataset["page"] === (page.under ?? page.id)) a.setAttribute("aria-current", "page");
      else a.removeAttribute("aria-current");
    }
    const inMore = pages.findIndex((p) => p.id === page.id) >= TABS && page.min === undefined;
    nav.querySelector(".more")?.classList.toggle("current", inMore);
    shown.abort();
    shown = new AbortController();
    clear(view, page);
    // The rest of a nested path names a room or a light: the statistics keep the route alone.
    viewed(id === page.id ? pathOf(id) : `${pathOf(page.id)}/:id`);
    page.render(view, shown.signal);
  };

  listen(show);
  const refresh = (): void => {
    draw();
    show();
  };
  refresh();
  return refresh;
}
