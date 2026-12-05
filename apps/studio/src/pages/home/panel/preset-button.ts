import { BOOKMARK_ADD, icon } from "../../../components/icon/icon.ts";
import { dismiss } from "./dismiss.ts";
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
  tooltip(button, t("panel.preset.add"));
  button.append(icon(BOOKMARK_ADD));
  return button;
}

/** The button of the head that saves the look as a preset. Its bubble asks for the name. */
export function presetButton(hooks: PresetHooks): PresetButton {
  const node = element("span", "panel-preset-head");
  const button = bookmarkButton();
  const bubble = element("div", "panel-bubble panel-preset-bubble");
  const submit = (): void => {
    const name = input.value.trim();
    if (name === "") return;
    close();
    hooks.save(name);
  };
  const input = nameField(submit);
  const title = element("span", "panel-label panel-preset-bubble-title");
  const save = element("button", "button xs primary", t("panel.preset.save"));
  save.type = "button";
  save.addEventListener("click", submit);
  const cancel = element("button", "button xs", t("modal.cancel"));
  cancel.type = "button";
  cancel.addEventListener("click", () => {
    close();
    hooks.cancel();
  });
  const actions = element("div", "panel-preset-actions");
  actions.append(cancel, save);
  bubble.append(title, input, actions);
  node.append(button, bubble);
  const set = (shown: boolean): void => {
    bubble.hidden = !shown;
    button.setAttribute("aria-expanded", String(shown));
  };
  const close = set.bind(null, false);
  const open = (name: string, editing: boolean): void => {
    input.value = name;
    title.textContent = t(editing ? "panel.preset.update" : "panel.preset.add");
    set(true);
    input.focus();
    input.select();
  };
  const shown = (): boolean => bubble.hidden !== true;
  button.addEventListener("click", () => {
    if (shown()) close();
    else {
      const { name, editing } = hooks.start();
      open(name, editing);
    }
  });
  dismiss(node, shown, close);
  set(false);
  return { node, open };
}
