// The first view of Live, with no grid: a small preview of a grid, the three steps and the Add button.

import { PLUS } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";

/** The cells of the preview, row by row: a pair of colors for a pad, `null` for an empty cell. */
const CELLS: readonly ([string, string] | null)[] = [
  ["#ff7a00", "#7c2d12"], ["#00c2b8", "#0050ff"], ["#ff0080", "#7c5cff"], null,
  ["#7c5cff", "#2b8cff"], null, ["#ffb35c", "#ff3d00"], ["#22c55e", "#00c2b5"],
  null, ["#2a1260", "#ff3d00"], null, null,
];
const KEYS = ["1", "2", "3", "", "Q", "", "E", "R", "", "S", "", ""];
/** The pad that the preview shows as playing. */
const LIT = 6;

function preview(): HTMLElement {
  const grid = element("div", "live-intro-preview");
  grid.setAttribute("aria-hidden", "true");
  CELLS.forEach((colors, at) => {
    const cell = element("span", colors === null ? "live-intro-cell empty" : "live-intro-cell");
    if (colors !== null) {
      cell.style.background = `linear-gradient(135deg, ${colors[0]}, ${colors[1]})`;
      cell.append(element("kbd", "", KEYS[at] ?? ""));
    }
    if (at === LIT) cell.classList.add("lit");
    grid.append(cell);
  });
  return grid;
}

/** `add` creates the first grid and opens it in Edit. */
export function intro(add: () => void): HTMLElement {
  const box = element("section", "live-intro");
  const text = element("div", "live-intro-text");
  const steps = element("ol", "live-intro-steps");
  for (const key of ["live.intro.step1", "live.intro.step2", "live.intro.step3"] as const) steps.append(element("li", "", t(key)));
  const start = button(t("live.intro.add"), { primary: true, before: PLUS });
  start.addEventListener("click", add);
  text.append(element("h1", "live-intro-title", t("live.intro.title")), element("p", "live-intro-body", t("live.intro.body")), steps, start);
  box.append(preview(), text);
  return box;
}
