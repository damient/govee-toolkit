// The photo is taken from a camera block of the room: its place and aim are the first guess of the pose.

import type { Block, Vec3 } from "../../../../core/stage.ts";
import { aimOf, cameras, lensTip } from "../camera.ts";
import { kindName } from "../widgets.ts";
import { line } from "../../../../components/line/line.ts";
import { element } from "../../../../core/dom.ts";
import { t } from "../../../../core/i18n.ts";

export interface CameraPick {
  /** A list when the room has several camera blocks, else `null`. */
  node: HTMLElement | null;
  pose: () => { eye: Vec3; forward: Vec3 };
}

/** `null` in a room with no camera block. */
export function cameraPicker(change: () => void): CameraPick | null {
  const all = cameras();
  const first = all[0];
  if (!first) return null;
  let chosen: Block = first;
  const pose = (): { eye: Vec3; forward: Vec3 } => ({ eye: lensTip(chosen), forward: aimOf(chosen) });
  if (all.length < 2) return { node: null, pose };
  const select = element("select", "");
  select.setAttribute("aria-label", t("stage.trace.camera.pick"));
  select.append(...all.map((o) => new Option(o.label || kindName("camera"), o.id)));
  select.addEventListener("change", () => {
    chosen = all.find((o) => o.id === select.value) ?? first;
    change();
  });
  const node = element("div", "trace-camera");
  node.append(line(t("stage.trace.camera.pick"), select));
  return { node, pose };
}
