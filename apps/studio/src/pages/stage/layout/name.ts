import { changed, checkpoint, on, state } from "./model.ts";
import type { TitleEdit } from "../../../components/title/title.ts";
import { t } from "../../../core/i18n.ts";

/** `NAME_MAX` of `crates/server/src/store.rs`: the server refuses a longer name. */
const NAME_MAX = 64;

/**
 * The name of the room in the title field. A valid name applies at each key, with one Undo step for each edit.
 * `taken` refuses the name of another room. An empty or taken name goes back to the last valid one on blur.
 */
export function roomName(taken: (name: string) => boolean): TitleEdit & { sync: (field: HTMLInputElement) => void } {
  let marked = false;
  return {
    label: t("setup.rooms.name"),
    maxLength: NAME_MAX,
    input: (value, field) => {
      const next = value.trim();
      field.setCustomValidity(next !== "" && taken(next) ? t("setup.rooms.taken") : "");
      if (next === "" || !field.checkValidity()) {
        field.reportValidity();
        return;
      }
      if (next === state.name) return;
      if (!marked) checkpoint();
      marked = true;
      state.name = next;
      changed({ panel: false });
    },
    blur: (field) => {
      marked = false;
      field.setCustomValidity("");
      field.value = state.name;
    },
    /** Undo and Redo change the name: the field follows while it does not hold the focus. */
    sync: (field) => {
      on("panel", () => {
        if (document.activeElement !== field) field.value = state.name;
      });
    },
  };
}
