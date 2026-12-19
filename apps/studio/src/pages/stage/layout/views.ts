// The choice of view: the iso view, which edits the room, or a 3D view of one side or of a camera block.

import "./views.css";
import { type Seg, seg } from "../../../components/seg/seg.ts";
import { element } from "../../../core/dom.ts";
import { type Look, object, state } from "./model.ts";
import { cameras, lensOf } from "./camera.ts";
import { lensBar } from "./lens.ts";
import { t } from "../../../core/i18n.ts";

const SIDES = ["front", "right", "back", "left"] as const;

/** The next side after a turn. A camera view goes back to the iso view. */
export function turnLook(step: number): boolean {
  const k = SIDES.findIndex((s) => s === state.look);
  if (k < 0) return false;
  state.look = SIDES[(k + step + 4) % 4] ?? "front";
  return true;
}

/** The look that is shown. A camera that left the room gives the iso view. */
export function lookOf(): Look {
  if (state.look.startsWith("camera:") && !object(state.look.slice(7))) state.look = "iso";
  return state.look;
}

export interface Views {
  node: HTMLElement;
  /** Shows the current view. Call it after a turn of the view or a change of the cameras. */
  sync: () => void;
}

/** `fit` frames the room again after a change. */
export function viewPicker(fit: () => void): Views {
  const node = element("div", "stage-views");
  const looks = element("div", "stage-looks");
  const frame = lensBar(() => lensOf(lookOf()));
  node.append(looks, frame.node);
  let picker: Seg<Look> | null = null;
  let names = "";
  const make = (): void => {
    const sides = (["iso", "front", "right", "back", "left"] as const).map((value) => ({ value: value as Look, label: t(`stage.side.${value}`) }));
    const lenses = cameras().map((o, i) => ({ value: `camera:${o.id}` as Look, label: o.label || t("stage.camera.n", { n: String(i + 1) }) }));
    picker = seg({
      label: t("stage.side.pick"),
      choices: [...sides, ...lenses],
      value: lookOf(),
      change: (look) => {
        state.look = look;
        fit();
      },
    });
    looks.replaceChildren(picker.node);
  };
  return {
    node,
    sync: () => {
      const now = JSON.stringify(cameras().map((o) => [o.id, o.label]));
      if (now !== names || !picker) {
        names = now;
        make();
      }
      picker?.set(lookOf());
      frame.sync();
    },
  };
}
