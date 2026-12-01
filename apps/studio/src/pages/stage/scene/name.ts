// The name of a new scene, asked in a modal before the scene is created.

import { ask } from "../../../components/modal/modal.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

/** The longest name that the server keeps. */
const NAME_MAX = 64;

function nameField(value: string): HTMLInputElement {
  const input = element("input", "modal-name");
  input.value = value;
  input.maxLength = NAME_MAX;
  // `showModal` focuses the first button without it, and Enter then answers that button.
  input.autofocus = true;
  input.setAttribute("aria-label", t("stage.scene.name"));
  input.addEventListener("input", () => {
    input.dispatchEvent(new Event("change", { bubbles: true }));
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    // The focus goes back to the menu that opened the modal: the same key must not press it again.
    event.preventDefault();
    input.closest("dialog")?.querySelector<HTMLButtonElement>(".button.primary:not(:disabled)")?.click();
  });
  requestAnimationFrame(() => {
    input.select();
  });
  return input;
}

/** `null` on a cancel. */
export async function askSceneName(start: string): Promise<string | null> {
  const input = nameField(start);
  const created = await ask({
    title: t("stage.scene.new"),
    content: input,
    ready: () => input.value.trim() !== "",
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("stage.scene.create"), value: true, primary: true },
    ],
  });
  return created ? input.value.trim() : null;
}
