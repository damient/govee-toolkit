import "./setup.css";
import { type Key, t } from "../../core/i18n.ts";
import { pathOf } from "../../core/router.ts";
import { title } from "../../components/title/title.ts";
import { element } from "../../core/dom.ts";

export interface Step {
  key: Key;
  page: string;
}

export interface Flow {
  title: Key;
  /** The name of the list for a screen reader. */
  label: Key;
  steps: Step[];
}

function steps(flow: Flow, at: number): HTMLElement[] {
  const list = element("ol", "steps");
  list.setAttribute("aria-label", t(flow.label));
  for (const [index, step] of flow.steps.entries()) {
    const item = element("li", index < at ? "done" : "");
    if (index < at) {
      const link = element("a", "", t(step.key));
      link.href = pathOf(step.page);
      item.append(link);
    } else {
      item.textContent = t(step.key);
    }
    if (index === at) item.setAttribute("aria-current", "step");
    list.append(item);
  }
  const position = { at: String(at + 1), count: String(flow.steps.length) };
  const short = element("span", "steps-short", t("setup.step.short", position));
  short.setAttribute("aria-label", t("setup.step.at", position));
  return [list, short];
}

/** The title of a page in steps, with the list of steps. `back` is a path. */
export function stepHead(view: HTMLElement, flow: Flow, at: number, back: string): void {
  view.classList.add("column");
  view.append(title({ text: t(flow.title), back, end: steps(flow, at) }));
}
