import { type Key, t } from "../../core/i18n.ts";
import { help } from "../../components/help/help.ts";

export interface Part<P extends string> {
  key: Key;
  /** What the part holds, in a tooltip beside the name. */
  help?: Key;
  part: P;
}

function checkbox(group: HTMLElement, key: Key, checked: boolean, hint?: Key): HTMLInputElement {
  const row = document.createElement("div");
  row.className = "choice";
  const label = document.createElement("label");
  const input = document.createElement("input");
  input.type = "checkbox";
  input.checked = checked;
  label.append(input, t(key));
  // Out of the label: a click on the badge does not toggle the box.
  row.append(label);
  if (hint) row.append(help(t(hint)));
  group.append(row);
  return input;
}

/** One checkbox per part, and All, which checks or clears every part. Answers the list and a reader of the checked parts. */
export function choices<P extends string>(parts: readonly Part<P>[], checked = false): [HTMLElement, () => P[]] {
  const group = document.createElement("fieldset");
  group.className = "choices";
  const inputs = parts.map(({ key, help: hint }) => checkbox(group, key, checked, hint));
  const all = checkbox(group, "reset.all", checked);
  all.addEventListener("change", () => {
    for (const input of inputs) input.checked = all.checked;
  });
  for (const input of inputs) {
    input.addEventListener("change", () => {
      const count = inputs.filter((item) => item.checked).length;
      all.checked = count === inputs.length;
      all.indeterminate = count > 0 && count < inputs.length;
    });
  }
  const chosen = (): P[] => parts.filter((_, i) => inputs[i]?.checked === true).map(({ part }) => part);
  return [group, chosen];
}
