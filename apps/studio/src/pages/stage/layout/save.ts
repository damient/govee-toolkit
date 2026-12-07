import { type Stage, saveStage } from "../../../core/stage.ts";
import { current } from "./model.ts";
import { saveButton } from "../save.ts";
import { t } from "../../../core/i18n.ts";

export interface Saver {
  button: HTMLButtonElement;
  /** Call after each change of the layout. */
  changed: () => void;
}

/** The Save button of the layout. A change stays on the page until a save. */
export function saver(signal: AbortSignal, saved: (stage: Stage) => void): Saver {
  let change = 0;
  let stored = 0;
  const { button, update } = saveButton(
    {
      dirty: () => change !== stored,
      write: async () => {
        const at = change;
        const stage = structuredClone(current());
        await saveStage(stage);
        stored = at;
        saved(stage);
      },
      saved: t("stage.saved"),
      failed: t("stage.save.failed"),
    },
    signal,
  );
  return {
    button,
    changed: () => {
      change += 1;
      update();
    },
  };
}
