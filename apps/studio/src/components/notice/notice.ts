import "./notice.css";
import { icon } from "../icon/icon.ts";
import { element } from "../../core/dom.ts";
import { more } from "../fault/fault.ts";

export interface Notice {
  /** The `d` attribute of the icon. */
  icon: string;
  title: string;
  body?: string;
  /** Its technical text goes under "More details", below the body. */
  failure?: unknown;
  /** A short label over the title, such as "Coming soon". */
  badge?: string;
  /** `ember` marks the next action, `dashed` a view that has no content yet. */
  tone?: "plain" | "ember" | "dashed";
  /** Buttons or links under the text. */
  actions?: Node[];
  /** `h1` when the card is the whole view. */
  level?: "h1" | "h2";
}

export function notice(card: Notice): HTMLElement {
  const box = element("section", `notice ${card.tone ?? "plain"}`);
  const mark = element("span", "notice-icon");
  mark.append(icon(card.icon));
  box.append(mark);
  if (card.badge !== undefined) box.append(element("span", "notice-badge", card.badge));
  box.append(element(card.level ?? "h2", "notice-title", card.title));
  if (card.body !== undefined) box.append(element("p", "notice-body", card.body));
  const link = card.failure === undefined ? null : more(card.failure);
  if (link) box.append(link);
  if (card.actions !== undefined && card.actions.length > 0) {
    const actions = element("div", "notice-actions");
    actions.append(...card.actions);
    box.append(actions);
  }
  return box;
}
