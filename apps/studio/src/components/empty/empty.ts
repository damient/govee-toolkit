import "./empty.css";
import { element } from "../../core/dom.ts";
import { notice } from "../notice/notice.ts";

export interface Empty {
  icon: string;
  title: string;
  body: string;
  actions?: Node[];
  stack?: boolean;
}

export function empty(card: Empty): HTMLElement {
  const box = element("div", "empty");
  box.append(notice({ ...card, tone: "ember" }));
  return box;
}
