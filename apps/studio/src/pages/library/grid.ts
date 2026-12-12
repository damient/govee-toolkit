import { element } from "../../core/dom.ts";
import { halo } from "../../components/halo/halo.ts";
import { icon } from "../../components/icon/icon.ts";

const ARROW = "M5 12h14M13 6l6 6-6 6";

const ROWS = 1;
/** A phone shows the cards of a section in one row that scrolls: this many before the card of `more`. */
const ROW_CARDS = 6;
const PHONE = matchMedia("(max-width: 700px)");

export type Fit = () => void;

/**
 * With `more`, the last cell gives way to a card that runs `more` when the cards do not fit in `ROWS`.
 * On a phone, the grid is a row that scrolls, and `ROW_CARDS` cards come before that card.
 */
export function grid(cards: HTMLLIElement[], more?: { label: string; run: () => void }): [HTMLUListElement, Fit] {
  const list = element("ul", "library-grid");
  // A card that an earlier grid of All hid shows again.
  for (const card of cards) card.hidden = false;
  list.append(...cards);
  if (more === undefined) {
    halo(list);
    return [list, () => {}];
  }
  list.classList.add("library-row");
  const cell = element("li", "library-card library-more halo");
  const button = element("button", "library-more-button");
  button.type = "button";
  const art = element("span", "library-art");
  art.append(icon(ARROW));
  button.append(art, element("span", "library-name", more.label));
  button.addEventListener("click", more.run);
  cell.append(button);
  list.append(cell);
  halo(list);
  const fit = (): void => {
    // The resolved value lists one size for each track that `auto-fill` makes.
    const columns = getComputedStyle(list).gridTemplateColumns.split(" ").length;
    const room = PHONE.matches ? ROW_CARDS + 1 : columns * ROWS;
    const over = cards.length > room;
    const shown = over ? room - 1 : cards.length;
    cards.forEach((card, index) => {
      card.hidden = index >= shown;
    });
    cell.hidden = !over;
  };
  return [list, fit];
}

export function follow(target: HTMLElement, signal: AbortSignal): (fits: Fit[]) => void {
  let current: Fit[] = [];
  const run = (): void => {
    for (const fit of current) fit();
  };
  const observer = new ResizeObserver(run);
  observer.observe(target);
  signal.addEventListener("abort", () => {
    observer.disconnect();
  });
  return (fits) => {
    current = fits;
    run();
  };
}
