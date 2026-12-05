import { BOOKMARK_ADD, icon } from "../../../components/icon/icon.ts";
import { pop, unpop } from "../../../components/popover/popover.ts";
import { element } from "../../../core/dom.ts";
import { nameField } from "./preset-form.ts";
import { t } from "../../../core/i18n.ts";
import { tooltip } from "../../../components/tooltip/tooltip.ts";

export interface PresetButton {
  node: HTMLElement;
  /** Shows the bubble with `name`. `editing` `true` saves into the preset that the panel edits. */
  open(name: string, editing: boolean): void;
}

export interface PresetHooks {
  /** The name and the mode that the bubble opens with. */
  start: () => { name: string; editing: boolean };
  save: (name: string) => void;
  /** Stops the edit of a preset. */
  cancel: () => void;
}

function bookmarkButton(): HTMLButtonElement {
  const button = element("button", "icon-button");
  button.type = "button";
  button.setAttribute("aria-label", t("panel.preset.add"));
  button.setAttribute("aria-haspopup", "dialog");
  button.setAttribute("aria-expanded", "false");
  tooltip(button, t("panel.preset.add"));
  button.append(icon(BOOKMARK_ADD));
  return button;
}

/**
 * The button of the head that saves the look as a preset. Its bubble asks for the name. A press outside the bubble
 * closes it and keeps the edit: the user can change the look, then save into the preset.
 */
export function presetButton(hooks: PresetHooks): PresetButton {
  const button = bookmarkButton();
  const open = (name: string, editing: boolean): void => {
    const input = nameField(() => {
      input.closest(".popover")?.querySelector<HTMLButtonElement>(".button.primary:not(:disabled)")?.click();
    });
    input.value = name;
    input.autofocus = true;
    input.addEventListener("input", () => {
      input.dispatchEvent(new Event("change", { bubbles: true }));
    });
    void pop<"save" | "cancel" | null>({
      anchor: button,
      title: t(editing ? "panel.preset.update" : "panel.preset.add"),
      content: input,
      ready: () => input.value.trim() !== "",
      dismissed: null,
      actions: [
        { label: t("modal.cancel"), value: "cancel" },
        { label: t("panel.preset.save"), value: "save", primary: true },
      ],
    }).then((answer) => {
      if (answer === "save") hooks.save(input.value.trim());
      else if (answer === "cancel") hooks.cancel();
    });
    input.select();
  };
  button.addEventListener("click", () => {
    if (unpop(button)) return;
    const { name, editing } = hooks.start();
    open(name, editing);
  });
  return { node: button, open };
}
