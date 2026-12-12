// The room of the Screen mode: the 3D view of a room of Stage and its screen. The screen is placed in Stage.

import type { Fixture, Stage } from "../../core/stage.ts";
import { close, on, open, state } from "../stage/layout/model.ts";
import type { Room } from "../../core/api.ts";
import { element } from "../../core/dom.ts";
import { install } from "../stage/layout/input.ts";
import { isoCanvas } from "../stage/layout/canvas.ts";
import { normalize } from "../stage/layout/lamp.ts";

export interface Layouts {
  stages: Stage[];
  fixtures: Fixture[];
}

export const stageOf = (layouts: Layouts, room: string): Stage | undefined =>
  layouts.stages.find((stage) => stage.room === room);

export const hasScreen = (stage: Stage | undefined): boolean => stage?.objects.some((block) => block.kind === "screen") === true;

/** The 3D view of `room`, with pan and zoom only. */
export function roomView(room: Room, layouts: Layouts, signal: AbortSignal): HTMLElement {
  const host = element("div", "dreamview-room");
  const stage = stageOf(layouts, room.id) ?? { room: room.id, size: [4, 3.5, 2.5], objects: [], lights: [] };
  const devices = room.devices.map(
    (id) => layouts.fixtures.find((d) => d.id === id) ?? { id, name: null, sku: null, family: null, category: null, length: null },
  );
  open(stage, devices, normalize, room.name);
  state.lit = false;
  signal.addEventListener("abort", close);
  const view = isoCanvas(host, signal);
  install(view.canvas, signal, false);
  on("render", view.draw);
  view.draw();
  return host;
}
