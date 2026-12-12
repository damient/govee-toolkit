// The Screen mode: the display, how the screen maps to the lights, and how the colors are read.

import { LIMITS, type Settings, WALLS, type Wall } from "../../core/dreamview.ts";
import type { Sources } from "../../core/dreamview-sources.ts";
import { type Key, t } from "../../core/i18n.ts";
import { changed, model } from "./model.ts";
import { list, option, row, section, select, slider, toggle } from "./fields.ts";
import type { Room } from "../../core/api.ts";
import { element } from "../../core/dom.ts";
import { gridEditor } from "./grid.ts";
import { seg } from "../../components/seg/seg.ts";

type Mapping = Settings["screen"]["mapping"];

const WALL_LABELS: Record<Wall, Key> = {
  north: "dreamview.wall.north",
  east: "dreamview.wall.east",
  south: "dreamview.wall.south",
  west: "dreamview.wall.west",
};

function displayPicker(found: Sources): HTMLSelectElement {
  const screen = model().screen;
  const options = [option("", t("dreamview.display.default"))];
  for (const display of found.displays) {
    const size = display.width > 0 ? ` (${String(display.width)} × ${String(display.height)})` : "";
    options.push(option(display.id, `${display.name}${size}`));
  }
  const value = screen.display ?? "";
  const node = select(t("dreamview.display"), options, value, (next) => {
    model().screen.display = next === "" ? null : next;
    changed();
  });
  if (node.value !== value) {
    node.append(option(value, value));
    node.value = value;
  }
  return node;
}

function roomList(rooms: Room[]): HTMLUListElement {
  const screen = model().screen;
  const place = screen.room ?? { room: rooms[0]?.id ?? "", wall: "north", mirror: false };
  const keep = (): void => {
    model().screen.room = place;
    changed();
  };
  const picker = select(
    t("dreamview.room"),
    rooms.map((room) => option(room.id, room.name)),
    place.room,
    (next) => {
      place.room = next;
      keep();
    },
  );
  const wall = seg<Wall>({
    label: t("dreamview.wall"),
    choices: WALLS.map((value) => ({ value, label: t(WALL_LABELS[value]) })),
    value: place.wall,
    change: (value) => {
      place.wall = value;
      keep();
    },
  });
  const mirror = toggle(t("dreamview.mirror"), place.mirror, (on) => {
    place.mirror = on;
    keep();
  });
  if (rooms.length === 0)
    return list(
      row({ label: t("dreamview.room.none"), control: element("span", ""), hint: t("dreamview.room.none.help") }),
    );
  return list(
    row({ label: t("dreamview.room"), control: picker, name: "room" }),
    row({ label: t("dreamview.wall"), hint: t("dreamview.wall.help"), control: wall.node, name: "wall" }),
    row({ label: t("dreamview.mirror"), hint: t("dreamview.mirror.help"), control: mirror, name: "mirror" }),
  );
}

function tuning(): HTMLUListElement {
  const screen = model().screen;
  const number = (
    key: "fps" | "saturation" | "smoothing",
    label: Key,
    hint: Key,
    step: number,
    show: (value: number) => string,
  ): HTMLLIElement => {
    const [min, max] = LIMITS[key];
    return row({
      label: t(label),
      hint: t(hint),
      name: key,
      control: slider({
        label: t(label),
        min,
        max,
        step,
        value: screen[key],
        show,
        change: (value) => {
          model().screen[key] = value;
          changed();
        },
      }),
    });
  };
  const borders = toggle(t("dreamview.borders"), screen.black_borders, (on) => {
    model().screen.black_borders = on;
    changed();
  });
  return list(
    number("fps", "dreamview.fps", "dreamview.fps.help", 1, (value) =>
      t("dreamview.fps.value", { fps: String(value) }),
    ),
    number("saturation", "dreamview.saturation", "dreamview.saturation.help", 0.05, (value) => `× ${value.toFixed(2)}`),
    number(
      "smoothing",
      "dreamview.smoothing",
      "dreamview.smoothing.help",
      0.05,
      (value) => `${String(Math.round(value * 100))}%`,
    ),
    row({ label: t("dreamview.borders"), hint: t("dreamview.borders.help"), control: borders, name: "black_borders" }),
  );
}

export interface Lamp {
  id: string;
  name: string;
}

export function screenSection(found: Sources, rooms: Room[], lamps: Lamp[]): HTMLElement {
  const screen = model().screen;
  const place = element("div", "dreamview-mapping");
  const draw = (mapping: Mapping): void => {
    place.replaceChildren(mapping === "grid" ? gridEditor(lamps) : roomList(rooms));
  };
  const mapping = seg<Mapping>({
    label: t("dreamview.mapping"),
    choices: [
      { value: "grid", label: t("dreamview.mapping.grid") },
      { value: "room", label: t("dreamview.mapping.room") },
    ],
    value: screen.mapping,
    change: (value) => {
      model().screen.mapping = value;
      changed();
      draw(value);
    },
  });
  draw(screen.mapping);
  const head = list(
    row({
      label: t("dreamview.display"),
      control: displayPicker(found),
      name: "display",
      ...(found.faults.displays === undefined ? {} : { hint: t("dreamview.display.fault") }),
    }),
    row({ label: t("dreamview.mapping"), hint: t("dreamview.mapping.help"), control: mapping.node, name: "mapping" }),
  );
  return section(t("dreamview.screen"), head, place, element("h2", "section-title", t("dreamview.tuning")), tuning());
}
