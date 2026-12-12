import { type Room, rooms, saveRooms } from "../../core/api.ts";
import { Failure } from "../../core/http.ts";

const same = (a: string[], b: string[]): boolean => a.length === b.length && a.every((id, i) => id === b[i]);

/**
 * Write the name, the lights and the audio output of `room`. A room with an empty `id` is new: the server gives it its
 * `id`. Answers the room as the server keeps it. Writes nothing when nothing changed. `audio` `undefined` is the
 * default output.
 */
export async function writeRoom(room: Room, name: string, devices: string[], audio?: string): Promise<Room> {
  if (room.id !== "" && room.name === name && same(room.devices, devices) && room.audio === audio) return room;
  const list = await rooms();
  const write = (item: Room): Room => {
    const next: Room = { ...item, name, devices };
    if (audio === undefined) delete next.audio;
    else next.audio = audio;
    return next;
  };
  const next = room.id === "" ? [...list, write({ id: "", name, devices })] : list.map((item) => (item.id === room.id ? write(item) : item));
  const saved = await saveRooms(next);
  const made = room.id === "" ? saved.find((item) => !list.some((old) => old.id === item.id)) : saved.find((item) => item.id === room.id);
  if (!made) throw new Failure("unreadable");
  return made;
}
