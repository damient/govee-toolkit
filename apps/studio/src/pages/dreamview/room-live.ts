// The 3D room of the Music mode, lit by the preview: each pixel takes the color of its zone, as in the Scene view of Stage.

import type { Pixel } from "../../core/stage.ts";
import type { Room } from "../../core/api.ts";
import { close, open } from "../stage/layout/model.ts";
import { type Layouts, withoutScreen } from "./room.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { litView } from "../stage/scene/view.ts";
import { normalize } from "../stage/layout/lamp.ts";
import { pixels } from "../../core/stage.ts";
import { t } from "../../core/i18n.ts";

export interface LitRoom {
  node: HTMLElement;
  /** Light the pixels with the colors of the preview: `#rrggbb` by zone, by device ID. */
  show: (colors: Record<string, string[]>) => void;
}

/** The pixel indexes of each light, in the order of `list`. */
function runsOf(list: Pixel[]): Map<string, number[]> {
  const runs = new Map<string, number[]>();
  list.forEach((pixel, index) => {
    const run = runs.get(pixel.light) ?? [];
    run.push(index);
    runs.set(pixel.light, run);
  });
  return runs;
}

/** By pixel: its zone in the colors of its light. A zone covers the same run of pixels as on the server. */
function zonesOf(runs: Map<string, number[]>, count: number, colors: Record<string, string[]>): Uint8Array {
  const rgb = new Uint8Array(count * 3);
  for (const [device, run] of runs) {
    const zones = colors[device] ?? [];
    zones.forEach((hex, zone) => {
      const value = Number.parseInt(hex.slice(1), 16);
      if (Number.isNaN(value)) return;
      const from = Math.floor((zone * run.length) / zones.length);
      const to = Math.min(run.length, Math.max(from + 1, Math.floor(((zone + 1) * run.length) / zones.length)));
      for (let index = from; index < to; index += 1) {
        const at = (run[index] ?? 0) * 3;
        rgb[at] = (value >> 16) & 0xff;
        rgb[at + 1] = (value >> 8) & 0xff;
        rgb[at + 2] = value & 0xff;
      }
    });
  }
  return rgb;
}

/** The 3D view of `room` without its screen, with pan and zoom only, for a running Live. The lights are dark until `show`. */
export function litRoom(room: Room, layouts: Layouts, signal: AbortSignal): LitRoom {
  const node = element("div", "dreamview-room");
  const stage = withoutScreen(layouts, room);
  const devices = room.devices.map(
    (id) => layouts.fixtures.find((d) => d.id === id) ?? { id, name: null, sku: null, family: null, category: null, length: null },
  );
  open(stage, devices, normalize, room.name);
  signal.addEventListener("abort", close);
  const lit = litView(node, signal);
  let count = 0;
  let runs = new Map<string, number[]>();
  pixels(room.id).then(
    (found) => {
      if (signal.aborted) return;
      count = found.length;
      runs = runsOf(found);
      lit.pixels(found);
    },
    (error: unknown) => {
      if (!signal.aborted) faultToast(error, t("stage.pixels.failed"));
    },
  );
  return {
    node,
    show(colors) {
      if (count > 0) lit.frame({ t: 0, rgb: zonesOf(runs, count, colors) });
    },
  };
}
