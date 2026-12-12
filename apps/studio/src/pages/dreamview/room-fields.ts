// The room of DreamView, and the link to Stage where the user places the screen of the room mapping.

import { type Layouts, hasScreen, stageOf } from "./room.ts";
import { bar, list, option, row, select } from "./fields.ts";
import { changed, model } from "./model.ts";
import type { Room } from "../../core/api.ts";
import { element } from "../../core/dom.ts";
import { stageHref } from "../stage/paths.ts";
import { t } from "../../core/i18n.ts";

/** The link to the room in Stage. The primary button when the room has no screen. */
function stageLink(room: string, placed: boolean): HTMLAnchorElement {
  const link = element("a", placed ? "button" : "button primary", t(placed ? "dreamview.room.edit" : "dreamview.room.place"));
  link.href = stageHref(room, "live");
  return link;
}

/** The row of the room mapping of Music: the link to the lights of the room in Stage. */
export function layoutFields(rooms: Room[]): HTMLUListElement {
  const room = model().room;
  if (rooms.length === 0 || room === null)
    return list(row({ label: t("dreamview.room.none"), control: element("span", ""), hint: t("dreamview.room.none.help") }));
  return list(
    row({ label: t("dreamview.room.layout"), hint: t("dreamview.room.music.help"), control: stageLink(room, true), inline: true }),
  );
}

/** The row of the room mapping: the link to the screen of the room in Stage. */
export function roomFields(rooms: Room[], layouts: Layouts): HTMLUListElement {
  const room = model().room;
  if (rooms.length === 0 || room === null)
    return list(row({ label: t("dreamview.room.none"), control: element("span", ""), hint: t("dreamview.room.none.help") }));
  const placed = hasScreen(stageOf(layouts, room));
  return list(
    row({
      label: t(placed ? "dreamview.room.screen" : "dreamview.room.screen.none"),
      hint: t("dreamview.room.screen.help"),
      control: stageLink(room, placed),
      inline: true,
    }),
  );
}

/** The first block of the panel: every room, or one room. All rooms leaves the grid mapping alone. `moved` runs after a change. */
export function roomSection(rooms: Room[], moved: () => void): HTMLElement {
  const all = option("", t("dreamview.room.all"));
  const picker = select(t("dreamview.room"), [all, ...rooms.map((room) => option(room.id, room.name))], model().room ?? "", (next) => {
    const settings = model();
    settings.room = next === "" ? null : next;
    // The chosen lights belong to the room before.
    settings.lights = [];
    if (settings.room === null) {
      settings.screen.mapping = "grid";
      settings.music.mapping = "lights";
    }
    changed();
    moved();
  });
  return bar(t("dreamview.room"), picker, "room");
}
