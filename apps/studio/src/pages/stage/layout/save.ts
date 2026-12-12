import { type Stage, saveStage } from "../../../core/stage.ts";
import { current, state } from "./model.ts";
import type { Room } from "../../../core/api.ts";
import { writeRoom } from "../members.ts";
import { saveButton } from "../save.ts";
import { t } from "../../../core/i18n.ts";

export interface Saver {
  button: HTMLButtonElement;
  /** Call after each change of the layout. */
  changed: () => void;
}

/** The Save button of the room: its name, its lights and its layout. A change stays on the page until a save. A new room counts as a change. */
export function saver(first: Room, signal: AbortSignal, saved: (room: Room, stage: Stage) => void): Saver {
  let room = first;
  let change = 0;
  let stored = 0;
  const { button, update } = saveButton(
    {
      dirty: () => change !== stored || room.id === "",
      write: async () => {
        const at = change;
        room = await writeRoom(room, state.name, state.devices.map((d) => d.id), state.audio);
        state.room = room.id;
        const stage = structuredClone(current());
        await saveStage(stage);
        stored = at;
        saved(room, stage);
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
