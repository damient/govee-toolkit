import "./name-input.css";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";

/** `done` gets the name on Enter and on a click out, and `null` on Esc. */
export function nameInput(value: string, done: (name: string | null) => void): HTMLInputElement {
  const input = element("input", "room-input");
  input.value = value;
  input.maxLength = 64;
  input.placeholder = t("setup.rooms.placeholder");
  input.setAttribute("aria-label", t("setup.rooms.name"));
  let over = false;
  const finish = (name: string | null): void => {
    if (over) return;
    over = true;
    done(name);
  };
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") finish(input.value.trim());
    if (event.key === "Escape") finish(null);
  });
  input.addEventListener("blur", () => {
    finish(input.value.trim());
  });
  return input;
}
