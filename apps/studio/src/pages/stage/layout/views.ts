// The choice of view: the iso view, or a flat view of one side. The rotate buttons and keys keep the kind of view.

import "./views.css";
import { type Seg, seg } from "../../../components/seg/seg.ts";
import { element } from "../../../core/dom.ts";
import { state } from "./model.ts";
import { t } from "../../../core/i18n.ts";

type Side = "iso" | "front" | "right" | "back" | "left";

/** The turn that shows each side. The right side faces +x, and the front faces +y. */
const TURNS: Record<Exclude<Side, "iso">, number> = { front: 0, left: 1, back: 2, right: 3 };
const SIDES: Side[] = ["front", "left", "back", "right"];

const sideOf = (): Side => (state.view.flat ? (SIDES[state.view.rot] ?? "front") : "iso");

export interface Views {
  node: HTMLElement;
  /** Shows the current view. Call it after a turn of the view. */
  sync: () => void;
}

/** `fit` frames the room again after a change. */
export function viewPicker(fit: () => void): Views {
  const choices = (["iso", "front", "right", "back", "left"] as const).map((value) => ({ value, label: t(`stage.side.${value}`) }));
  const picker: Seg<Side> = seg({
    label: t("stage.side.pick"),
    choices,
    value: sideOf(),
    change: (side) => {
      if (side === "iso") state.view.flat = false;
      else Object.assign(state.view, { flat: true, rot: TURNS[side] });
      fit();
    },
  });
  const node = element("div", "stage-views");
  node.append(picker.node);
  return {
    node,
    sync: () => {
      picker.set(sideOf());
    },
  };
}
