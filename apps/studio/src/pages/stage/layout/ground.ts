import type { Floor } from "../../../core/stage.ts";
import { changed, checkpoint, state } from "./model.ts";
import { element } from "../../../core/dom.ts";
import { toggle } from "../../../components/switch/switch.ts";
import { seg } from "../../../components/seg/seg.ts";
import { t } from "../../../core/i18n.ts";

const FLOORS: readonly Floor[] = ["flat", "gravel", "grass"];

export function outdoor(): HTMLElement {
  const row = element("label", "stage-toggle");
  const text = element("span", "stage-field-name", t("stage.room.outdoor"));
  const button = toggle(
    state.outdoor,
    (on) => {
      checkpoint();
      state.outdoor = on;
      changed({ panel: false });
    },
    t("stage.room.outdoor"),
  );
  row.append(text, button);
  return row;
}

export function floor(): HTMLElement {
  const box = element("div", "stage-field wide");
  const picker = seg({
    label: t("stage.room.floor"),
    choices: FLOORS.map((value) => ({ value, label: t(`stage.room.floor.${value}`) })),
    value: state.floor,
    change: (value) => {
      checkpoint();
      state.floor = value;
      changed({ panel: false });
    },
  });
  box.append(element("span", "stage-field-name", t("stage.room.floor")), picker.node);
  return box;
}
