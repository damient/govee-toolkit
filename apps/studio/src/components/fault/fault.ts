import "./fault.css";
import { detail, t } from "../../core/i18n.ts";
import { Failure } from "../../core/http.ts";
import { element } from "../../core/dom.ts";

/** The message that a light gave for a change that it did not take. */
export const lightFault = (message: string | null): Failure => new Failure("light", message ?? "");

/**
 * A "More details" link that shows the technical text of `failure`, or `null`
 * when it has none. It is phrasing content: it goes in a paragraph.
 */
export function more(failure: unknown): HTMLElement | null {
  if (failure === undefined) return null;
  const text = detail(failure);
  if (text === "") return null;
  const box = element("span", "fault-more");
  const toggle = element("button", "fault-toggle", t("error.details"));
  toggle.type = "button";
  toggle.setAttribute("aria-expanded", "false");
  const code = element("code", "fault-detail", text);
  code.hidden = true;
  toggle.addEventListener("click", () => {
    const open = code.hidden === true;
    code.hidden = !open;
    toggle.textContent = t(open ? "error.less" : "error.details");
    toggle.setAttribute("aria-expanded", String(open));
  });
  box.append(toggle, code);
  return box;
}
