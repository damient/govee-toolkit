import { element } from "../../core/dom.ts";
import { familyIcon } from "../../components/family/family.ts";
import { t } from "../../core/i18n.ts";

/** A light that a scene can hold. */
export interface LightChoice {
  id: string;
  name: string;
  family: string | null;
  sku: string | null;
  checked: boolean;
}

/** A check box per light. `chosen` answers the IDs in the order of `choices`. */
export function lightPicker(choices: LightChoice[]): { node: HTMLElement; chosen: () => string[] } {
  const list = element("fieldset", "scene-lights");
  list.append(element("legend", "scene-label", t("scene.pick.lights")));
  const inputs = choices.map((choice) => {
    const row = element("label", "scene-light");
    const input = element("input", "");
    Object.assign(input, { type: "checkbox", value: choice.id, checked: choice.checked });
    const mark = element("span", "scene-light-icon");
    mark.append(familyIcon(choice.family));
    row.append(input, mark, element("span", "scene-light-name", choice.name), element("span", "scene-light-sku", choice.sku ?? ""));
    list.append(row);
    return input;
  });
  return { node: list, chosen: () => inputs.filter((input) => input.checked).map((input) => input.value) };
}
