import { ask } from "../../../components/modal/modal.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";
import { NAME_MAX, presets } from "../../../core/presets.ts";

export function defaultName(): string {
  const taken = new Set(presets().map((preset) => preset.name));
  let n = presets().length + 1;
  while (taken.has(t("panel.preset.default", { n: String(n) }))) n += 1;
  return t("panel.preset.default", { n: String(n) });
}

/** Enter calls `enter`. */
export function nameField(enter: () => void): HTMLInputElement {
  const input = element("input", "panel-preset-name");
  input.maxLength = NAME_MAX;
  input.setAttribute("aria-label", t("panel.preset.name"));
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    enter();
  });
  return input;
}

export function confirmDelete(name: string): Promise<boolean> {
  return ask({
    title: t("panel.preset.delete.title", { name }),
    body: t("panel.preset.delete.body"),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("panel.preset.delete"), value: true, primary: true },
    ],
  });
}
