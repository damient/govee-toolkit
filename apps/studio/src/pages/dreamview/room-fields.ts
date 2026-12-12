// The settings of the room mapping: the room, and a link to Stage, where the user places the screen.

import { type Layouts, hasScreen, stageOf } from "./room.ts";
import { list, option, row, select } from "./fields.ts";
import { changed, model } from "./model.ts";
import type { Room } from "../../core/api.ts";
import { element } from "../../core/dom.ts";
import { stageHref } from "../stage/paths.ts";
import { t } from "../../core/i18n.ts";

/** The link to the room in Stage. The primary button when the room has no screen. */
function stageLink(room: string, placed: boolean): HTMLAnchorElement {
  const link = element("a", placed ? "button" : "button primary", t(placed ? "dreamview.room.edit" : "dreamview.room.place"));
  link.href = stageHref(room);
  return link;
}

/** The rows of the room mapping. `moved` runs when the user picks another room. */
export function roomFields(rooms: Room[], layouts: Layouts, moved: () => void): HTMLUListElement {
  const place = model().screen.room;
  if (rooms.length === 0 || place === null)
    return list(row({ label: t("dreamview.room.none"), control: element("span", ""), hint: t("dreamview.room.none.help") }));
  const picker = select(
    t("dreamview.room"),
    rooms.map((room) => option(room.id, room.name)),
    place.room,
    (next) => {
      place.room = next;
      changed();
      moved();
    },
  );
  const placed = hasScreen(stageOf(layouts, place.room));
  return list(
    row({ label: t("dreamview.room"), control: picker, name: "room" }),
    row({
      label: t(placed ? "dreamview.room.screen" : "dreamview.room.screen.none"),
      hint: t("dreamview.room.screen.help"),
      control: stageLink(place.room, placed),
    }),
  );
}
