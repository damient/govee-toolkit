import { help } from "../../components/help/help.ts";
import { element } from "../../core/dom.ts";
import { type Key, t } from "../../core/i18n.ts";

export function row(name: Key, control: HTMLElement, hint?: Key): HTMLLIElement {
  const label = element("span", "grow", t(name));
  if (hint) label.append(" ", help(t(hint)));
  const li = document.createElement("li");
  li.append(label, control);
  return li;
}
