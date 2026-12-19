import type { Room } from "../../core/api.ts";
import { t } from "../../core/i18n.ts";
import { queryOf, setQuery } from "../../core/router.ts";
import { readLocal, writeLocal } from "../../core/prefs.ts";

/** A select of `rooms` with "All rooms" first. `null` is "All rooms". An unknown `value` shows "All rooms". */
export function roomSelect(rooms: readonly Room[], value: string | null, change: (room: string | null) => void): HTMLSelectElement {
  const node = document.createElement("select");
  node.setAttribute("aria-label", t("stage.room"));
  node.add(new Option(t("stage.rooms.all"), ""));
  for (const room of rooms) node.add(new Option(room.name, room.id));
  node.value = rooms.some((room) => room.id === value) ? (value ?? "") : "";
  node.addEventListener("change", () => {
    change(node.value === "" ? null : node.value);
  });
  return node;
}

/** The room of the select. */
export const roomOf = (node: HTMLSelectElement): string | null => (node.value === "" ? null : node.value);

/** Home, Library and Stage share this choice. Home writes `""` for all the rooms. */
const KEPT = "home.room";
const QUERY = "room";

/** The room of `?room=`, else the room that the user picked last. `null` for an unknown room. */
export function pickedRoom(rooms: readonly Room[]): string | null {
  const asked = queryOf(QUERY) ?? readLocal(KEPT, rooms.map((room) => room.id), "");
  return rooms.some((room) => room.id === asked) ? asked : null;
}

/** Keep `room` for the other pages, and show it in the address. */
export function keepRoom(room: string | null): void {
  writeLocal(KEPT, room ?? "");
  setQuery(QUERY, room);
}
