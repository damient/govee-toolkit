import "./empty.css";
import { element } from "../../core/dom.ts";
import { notice } from "../notice/notice.ts";

export interface Empty {
  /** The `d` attribute of the icon. */
  icon: string;
  title: string;
  body: string;
  /** Buttons or links under the text. */
  actions?: Node[];
  /** Put the actions one under the other. */
  stack?: boolean;
}

/**
 * The view of a page that has nothing to show yet. The page shows its title and this block, and no other content.
 */
export function empty(card: Empty): HTMLElement {
  const box = element("div", "empty");
  box.append(notice({ ...card, tone: "ember" }));
  return box;
}
