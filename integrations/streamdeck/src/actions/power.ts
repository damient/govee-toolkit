import { isLit } from "../commands/lights.ts";
import { Switch } from "../commands/power.ts";
import type { Studio } from "../studio/studio.ts";
import { wrap } from "../title.ts";
import { type Look, StudioKey, wantedOf } from "./base.ts";

/** The settings of a key for a room. `roomName` is for the title before Studio answers. */
export interface RoomSettings extends Record<string, string> {
  room: string;
  roomName: string;
}

export const roomTitle = (studio: Studio, { room = "", roomName = "" }: Partial<RoomSettings>): string =>
  room === "" ? "" : wrap(studio.rooms.find((item) => item.id === room)?.name ?? roomName);

export class PowerKey extends StudioKey<RoomSettings & { power: string }> {
  /** By room: two keys of one room share their commands. */
  readonly #switches = new Map<string, Switch>();

  constructor(studio: Studio) {
    super("power", studio);
  }

  look(settings: Partial<RoomSettings>): Look {
    const on = isLit(this.studio, settings.room);
    const title = roomTitle(this.studio, settings);
    return { state: on ? 1 : 0, image: title === "" ? null : `imgs/actions/power-${on ? "on" : "off"}-room.svg`, title };
  }

  press({ power, room = "" }: Partial<RoomSettings & { power: string }>, desired: 0 | 1 | null): Promise<void> {
    const found = this.#switches.get(room) ?? new Switch(this.studio, room);
    this.#switches.set(room, found);
    return found.press(wantedOf(power, desired));
  }
}
