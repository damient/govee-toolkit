import { type CodeField, codeField } from "./code.ts";
import { element } from "../../core/dom.ts";
import { help } from "../help/help.ts";
import { t } from "../../core/i18n.ts";

export interface CodePair {
  /** Fires `input` on each change of a box. */
  node: HTMLElement;
  /** The code, once the two fields hold the same 6 digits. Else `null`. */
  value: () => string | null;
  focus: () => void;
}

function row(text: string, field: CodeField, hint?: string): HTMLElement {
  const label = element("span", "code-label", text);
  if (hint !== undefined) label.append(help(hint));
  const node = element("div", "code-row");
  node.append(label, field.node);
  return node;
}

/**
 * A new code and the same code again, so that a typo does not lock out the user. The message under the second field
 * shows when it holds 6 digits that differ from the first.
 */
export function codePair(hint?: string): CodePair {
  const first = codeField(t("access.code"), "off");
  const again = codeField(t("access.confirm"), "off");
  const message = element("p", "code-error");
  message.setAttribute("role", "alert");
  const node = element("div", "code-pair");
  node.append(row(t("access.code"), first, hint), row(t("access.confirm"), again), message);
  first.node.addEventListener("input", () => {
    if (first.complete() && again.value() === "") again.focus();
  });
  node.addEventListener("input", () => {
    const differ = first.complete() && again.complete() && first.value() !== again.value();
    message.textContent = differ ? t("access.mismatch") : "";
  });
  return {
    node,
    value: () => (first.complete() && first.value() === again.value() ? first.value() : null),
    focus: first.focus,
  };
}
