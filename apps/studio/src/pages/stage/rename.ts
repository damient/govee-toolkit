import { type Room, rooms, saveRooms } from "../../core/api.ts";
import { field, nameInput } from "../home/scene-form.ts";
import { saveScene, scene } from "../../core/stage.ts";
import { ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";

const sameName = (a: string, b: string): boolean => a.localeCompare(b, undefined, { sensitivity: "accent" }) === 0;

/** Ask a new name. Answers `null` on Cancel or for the same name. `taken` refuses a name, with its message beside the field. */
async function askName(title: string, name: string, taken?: (name: string) => string | null): Promise<string | null> {
  const input = nameInput(name);
  const error = element("p", "stage-field-error");
  error.hidden = true;
  const form = element("div", "scene-form");
  form.append(field(t("scene.name"), input), error);
  const ok = await ask({
    title,
    content: form,
    ready: () => {
      const problem = taken?.(input.value.trim()) ?? null;
      error.textContent = problem ?? "";
      error.hidden = problem === null;
      return input.value.trim() !== "" && problem === null;
    },
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("stage.rename"), value: true, primary: true },
    ],
  });
  const next = input.value.trim();
  return ok && next !== name ? next : null;
}

/** Ask a new name for a scene and write it. Answers `true` when the server took the name. */
export async function renameScene(track: string | null, id: string, name: string): Promise<boolean> {
  const next = await askName(t("stage.scene.rename.title"), name);
  if (next === null) return false;
  try {
    const data = await scene(track, id);
    await saveScene(track, id, { ...data, name: next });
    return true;
  } catch (error) {
    faultToast(error, t("stage.rename.failed", { name }));
    return false;
  }
}

/** Ask a new name for a room and write the rooms. Answers `true` when the server took the name. */
export async function renameRoom(room: Room, all: Room[]): Promise<boolean> {
  const taken = (value: string): string | null =>
    all.some((other) => other.id !== room.id && sameName(other.name, value)) ? t("setup.rooms.taken") : null;
  const next = await askName(t("stage.room.rename.title"), room.name, taken);
  if (next === null) return false;
  try {
    const list = await rooms();
    for (const item of list) if (item.id === room.id) item.name = next;
    await saveRooms(list);
    return true;
  } catch (error) {
    faultToast(error, t("stage.rename.failed", { name: room.name }));
    return false;
  }
}
