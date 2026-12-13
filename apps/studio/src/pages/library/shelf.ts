// A page of cards in sections, with segments that pick one section or All. Library and Stage use it.
// A click on the segment that is checked goes back to All.

import { type Fit, follow, grid } from "./grid.ts";
import { type Key, t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";
import { seg } from "../../components/seg/seg.ts";

export interface Section<S extends string> {
  segment: S;
  cards: HTMLLIElement[];
  /** All leaves the section out when it has no card. */
  optional?: boolean;
  /** The text in place of the cards when the section has none. The default is `library.none`. */
  none?: string;
}

export interface ShelfSpec<S extends string> {
  label: string;
  order: readonly S[];
  labels: Record<S | "all", Key>;
  /** The segment of the page. It stays while the user moves between pages. */
  memory: { segment: S | "all" };
}

export interface Shelf<S extends string> {
  group: HTMLElement;
  body: HTMLElement;
  draw: (sections: Section<S>[]) => void;
}

function toTop(node: HTMLElement): void {
  for (let box: HTMLElement | null = node; box !== null; box = box.parentElement) box.scrollTop = 0;
}

function spacer(heading: HTMLElement): HTMLElement {
  heading.classList.add("spacer");
  heading.setAttribute("aria-hidden", "true");
  return heading;
}

export function shelf<S extends string>(spec: ShelfSpec<S>, signal: AbortSignal): Shelf<S> {
  const body = element("div", "library-body");
  let last: Section<S>[] = [];
  const fit = follow(body, signal);
  const draw = (sections: Section<S>[]): void => {
    last = sections;
    const fits: Fit[] = [];
    const all = spec.memory.segment === "all";
    const shown = sections.filter((part) => (all ? part.optional !== true || part.cards.length > 0 : part.segment === spec.memory.segment));
    // A play draws the rows again: each one keeps its scroll.
    const lefts = new Map([...body.querySelectorAll<HTMLElement>(".library-row")].map((row) => [row.dataset["segment"], row.scrollLeft]));
    body.replaceChildren(...shown.flatMap((part) => parts(part, all, fits)));
    fit(fits);
    for (const row of body.querySelectorAll<HTMLElement>(".library-row")) row.scrollLeft = lefts.get(row.dataset["segment"]) ?? 0;
  };
  const segments = seg<S | "all">({
    label: spec.label,
    choices: (["all", ...spec.order] as const).map((value) => ({ value, label: t(spec.labels[value]) })),
    value: spec.memory.segment,
    again: "all",
    change: (value) => {
      spec.memory.segment = value;
      draw(last);
    },
  });
  const go = (to: S): void => {
    spec.memory.segment = to;
    segments.set(to, true);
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
    list.dataset["segment"] = part.segment;
    fits.push(fitList);
    return [heading, list];
  };
  return { group: segments.node, body, draw };
}
