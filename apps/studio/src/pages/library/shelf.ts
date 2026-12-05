// A page of cards in sections, with segments that pick one section or All. Library and Stage use it.

import { type Fit, follow, grid } from "./grid.ts";
import { type Key, t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";

export interface Section<S extends string> {
  segment: S;
  cards: HTMLLIElement[];
  /** All leaves the section out when it has no card. */
  optional?: boolean;
  /** The text in place of the cards when the section has none. The default is `library.none`. */
  none?: string;
}

export interface ShelfSpec<S extends string> {
  /** The name of the segments, for a screen reader. */
  label: string;
  /** The segments after All, in their order. */
  order: readonly S[];
  labels: Record<S | "all", Key>;
  /** The segment of the page. It stays while the user moves between pages. */
  memory: { segment: S | "all" };
}

export interface Shelf<S extends string> {
  /** The segments, for the title of the page. */
  group: HTMLElement;
  body: HTMLElement;
  /** Show `sections`, and again with each change of the segment. */
  draw: (sections: Section<S>[]) => void;
}

function option<S extends string>(spec: ShelfSpec<S>, value: S | "all", name: string, change: () => void): HTMLLabelElement {
  const label = element("label", "");
  const input = element("input", "");
  input.type = "radio";
  input.name = name;
  input.value = value;
  input.checked = value === spec.memory.segment;
  input.addEventListener("change", () => {
    spec.memory.segment = value;
    change();
  });
  label.append(input, t(spec.labels[value]));
  return label;
}

/** Set the scroll of `node`, and of each box that holds it, to the top. */
function toTop(node: HTMLElement): void {
  for (let box: HTMLElement | null = node; box !== null; box = box.parentElement) box.scrollTop = 0;
}

/** Keep the place of `heading`, which a single segment hides. */
function spacer(heading: HTMLElement): HTMLElement {
  heading.classList.add("spacer");
  heading.setAttribute("aria-hidden", "true");
  return heading;
}

let count = 0;

export function shelf<S extends string>(spec: ShelfSpec<S>, signal: AbortSignal): Shelf<S> {
  const body = element("div", "library-body");
  const group = element("div", "seg");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", spec.label);
  const name = `shelf-${String((count += 1))}`;
  let last: Section<S>[] = [];
  const fit = follow(body, signal);
  const draw = (sections: Section<S>[]): void => {
    last = sections;
    const fits: Fit[] = [];
    const all = spec.memory.segment === "all";
    const shown = sections.filter((part) => (all ? part.optional !== true || part.cards.length > 0 : part.segment === spec.memory.segment));
    body.replaceChildren(...shown.flatMap((part) => parts(part, all, fits)));
    fit(fits);
  };
  const go = (to: S): void => {
    spec.memory.segment = to;
    const input = group.querySelector<HTMLInputElement>(`input[value="${to}"]`);
    if (input !== null) {
      input.checked = true;
      input.focus();
    }
    draw(last);
    toTop(body);
  };
  const parts = (part: Section<S>, all: boolean, fits: Fit[]): HTMLElement[] => {
    const heading = element("h2", "library-heading", t(spec.labels[part.segment]));
    if (part.cards.length === 0) {
      const none = element("p", "library-none", part.none ?? t("library.none"));
      return all ? [heading, none] : [spacer(heading), none];
    }
    if (!all) return [spacer(heading), grid(part.cards)[0]];
    const more = { label: t("library.more", { count: String(part.cards.length) }), run: () => { go(part.segment); } };
    const [list, fitList] = grid(part.cards, more);
    fits.push(fitList);
    return [heading, list];
  };
  group.append(...(["all", ...spec.order] as const).map((value) => option(spec, value, name, () => { draw(last); })));
  return { group, body, draw };
}
