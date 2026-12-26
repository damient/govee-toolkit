import type { Floor } from "../../../core/stage.ts";
import { changed, checkpoint, state } from "../../../components/room-view/model.ts";
import { line } from "../../../components/line/line.ts";
import { seg } from "../../../components/seg/seg.ts";
import { switchRow } from "../../../components/room-view/widgets.ts";
import { t } from "../../../core/i18n.ts";

const FLOORS: readonly Floor[] = ["flat", "gravel", "grass"];

export const outdoor = (): HTMLElement =>
  switchRow(t("stage.room.outdoor"), state.outdoor, (on) => {
    checkpoint();
    state.outdoor = on;
    changed({ panel: false });
  });

export function floor(): HTMLElement {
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
  return line(t("stage.room.floor"), picker.node);
}
