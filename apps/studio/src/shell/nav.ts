import "./shell.css";
import { type Glyph, glyph } from "../components/icon/pages.ts";
import { type Key, t } from "../core/i18n.ts";
import { MAXIMIZE } from "../components/icon/icon.ts";
import { notice } from "../components/notice/notice.ts";
import { currentId, go, listen, pathOf } from "../core/router.ts";
import { viewed } from "../core/stats.ts";

/** A view at the path `/<id>`. */
export interface Route {
  id: string;
  label: Key;
  /**
   * The smallest screen that shows the view. The navigation of a smaller
   * screen leaves it out, and the view says that it is not available there.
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
  /** Runs when the user picks the entry of the view on the screen, before the view draws again. */
  reset?: () => void;
}

export interface Page extends Route {
  icon: Glyph;
  /** `false` leaves the page out of the tab bar of a phone. The view still shows there. */
  tab?: false;
}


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
  if (page.tab === false) a.dataset["tab"] = "no";
  // The name of the link when the rail hides the labels.
  a.title = t(page.label);
  a.append(glyph(page.icon), label(t(page.label)));
  a.addEventListener("click", () => {
    if (currentId() === page.id) page.reset?.();
  });
  return a;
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
  // The cover of DreamView reads it.
  view.dataset["page"] = route.under ?? route.id;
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

/** The rail: the top group, a gap, the middle group, a spacer, the foot group. */
function drawNav(nav: HTMLElement, groups: [Page[], Page[], Page[]]): void {
  nav.setAttribute("aria-label", t("nav.main"));
  const [top, middle, foot] = groups.map((group) => group.map((page) => link(page)));
  const gap = document.createElement("div");
  gap.className = "gap";
  const spacer = document.createElement("div");
  spacer.className = "spacer";
  nav.replaceChildren(...(top ?? []), gap, ...(middle ?? []), spacer, ...(foot ?? []));
}

/**
 * `groups` are the top, the middle and the foot of the side rail. `hidden` are views with
 * no entry in the navigation. Call the function that it returns after a change of language.
 */
export function mount(nav: HTMLElement, view: HTMLElement, groups: [Page[], Page[], Page[]], hidden: Route[] = []): () => void {
  const pages = groups.flat();
  const routes: Route[] = [...pages, ...hidden];

  const draw = (): void => {
    drawNav(nav, groups);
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
