// The Screen mode: the display, how the screen maps to the lights, and how the colors are read.

import { LIMITS, type Settings } from "../../core/dreamview.ts";
import type { Sources } from "../../core/dreamview-sources.ts";
import { type Key, t } from "../../core/i18n.ts";
import { changed, model } from "./model.ts";
import { bar, brightnessRow, list, option, row, section, select, slider, switchRow } from "./fields.ts";
import { toggle } from "../../components/switch/switch.ts";
import type { Layouts } from "./room.ts";
import { roomFields } from "./room-fields.ts";
import type { Room } from "../../core/api.ts";
import { element } from "../../core/dom.ts";
import { gridResized } from "./grid.ts";
import { seg } from "../../components/seg/seg.ts";
import { sizeFields } from "./grid-tools.ts";
import { BROWSER, canShare } from "../../core/screen-share.ts";
import { shareHelp } from "./share-help.ts";

export type Mapping = Settings["screen"]["mapping"];

function displayPicker(found: Sources): HTMLSelectElement {
  const screen = model().screen;
  const options = [option("", t("dreamview.display.default")), option(BROWSER, t("dreamview.display.browser"))];
  for (const display of found.displays) {
    const size = display.width > 0 ? ` (${String(display.width)} × ${String(display.height)})` : "";
    options.push(option(display.id, `${display.name}${size}`));
  }
  const value = screen.display ?? "";
  const node = select(t("dreamview.display"), options, value, (next) => {
    model().screen.display = next === "" ? null : next;
    changed();
    if (next === BROWSER && !canShare()) void shareHelp();
  });
  if (node.value !== value) {
    node.append(option(value, value));
    node.value = value;
  }
  return node;
}

function tuning(): HTMLUListElement {
  const screen = model().screen;
  const number = (
    key: "saturation" | "smoothing",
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
  const borders = toggle(
    screen.black_borders,
    (on) => {
      model().screen.black_borders = on;
      changed();
    },
    t("dreamview.borders"),
  );
  return list(
    number("saturation", "dreamview.saturation", "dreamview.saturation.help", 0.05, (value) => `× ${value.toFixed(2)}`),
    number(
      "smoothing",
      "dreamview.smoothing",
      "dreamview.smoothing.help",
      0.05,
      (value) => `${String(Math.round(value * 100))}%`,
    ),
    brightnessRow(),
    switchRow({ label: t("dreamview.borders"), hint: t("dreamview.borders.help"), control: borders, name: "black_borders" }),
  );
}

export interface Lamp {
  id: string;
  name: string;
}

/** The blocks of the Screen mode: the mapping, the display and the settings. `mapped` runs after a change of mapping or of room, and draws the panel again. */
export function screenPanel(found: Sources, rooms: Room[], layouts: Layouts, mapped: () => void): HTMLElement[] {
  const screen = model().screen;
  const place = element("div", "dreamview-mapping");
  const draw = (mapping: Mapping): void => {
    if (mapping === "grid") {
      const size = sizeFields(gridResized);
      place.replaceChildren(list(row({ label: t("dreamview.grid.size"), control: size, inline: true })));
      return;
    }
    if (model().room === null && rooms[0] !== undefined) model().room = rooms[0].id;
    place.replaceChildren(roomFields(rooms, layouts));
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
      draw(value);
      changed();
      mapped();
    },
  });
  draw(screen.mapping);
  const screenTitle =
    found.faults.displays === undefined ? t("dreamview.screen") : { text: t("dreamview.screen"), hint: t("dreamview.display.fault") };
  const heading = { text: t("dreamview.mapping"), hint: t("dreamview.mapping.help") };
  return [
    bar(heading, mapping.node, "mapping", place),
    bar(screenTitle, displayPicker(found), "display"),
    section("settings", t("dreamview.settings"), true, tuning()),
  ];
}
