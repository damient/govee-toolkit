import { type Stage, saveStage } from "../../../core/stage.ts";
import { current, state } from "../../../components/room-view/model.ts";
import type { Room } from "../../../core/api.ts";
import { writeRoom } from "../members.ts";
import { Saved, saveButton } from "../../../components/save/save.ts";
import { t } from "../../../core/i18n.ts";

export interface Saver {
  button: HTMLButtonElement;
  /** Call after each change of the layout. */
  changed: () => void;
}

/** What Save writes, without the id of the room, which a save of a new room sets. */
function written(): unknown {
  const { room: _, ...stage } = current();
  return { name: state.name, audio: state.audio ?? null, devices: state.devices.map((d) => d.id), stage };
}

/** A change stays on the page until a save. A new room can be saved before a change, and a leave without a change does not ask. A layout that comes back to the saved one has no change. */
export function saver(first: Room, signal: AbortSignal, saved: (room: Room, stage: Stage) => void): Saver {
  let room = first;
  const last = new Saved(written);
  const { button, update } = saveButton(
    {
      dirty: () => last.dirty(),
      ready: () => room.id === "" || last.dirty(),
      write: async () => {
        const at = last.text();
        room = await writeRoom(room, state.name, state.devices.map((d) => d.id), state.audio);
        state.room = room.id;
        const stage = structuredClone(current());
        await saveStage(stage);
        last.take(at);
        saved(room, stage);
      },
      saved: t("stage.saved"),
      failed: () => t("stage.save.failed"),
      leave: t("stage.leave.body"),
    },
    signal,
  );
  return {
    button,
    changed: update,
  };
}
