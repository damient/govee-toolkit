import type { Fixture, Stage } from "../../core/stage.ts";
import { close, on, open, state } from "../../components/room-view/model.ts";
import type { Room } from "../../core/api.ts";
import { element } from "../../core/dom.ts";
import { install } from "../../components/room-view/input.ts";
import { isoCanvas } from "../../components/room-view/canvas.ts";
import { normalize } from "../../components/room-view/lamp.ts";

export interface Layouts {
  stages: Stage[];
  fixtures: Fixture[];
}

export const stageOf = (layouts: Layouts, room: string): Stage | undefined =>
  layouts.stages.find((stage) => stage.room === room);

export const hasScreen = (stage: Stage | undefined): boolean => stage?.objects.some((block) => block.kind === "screen") === true;

export function withoutScreen(layouts: Layouts, room: Room): Stage {
  const placed = stageOf(layouts, room.id) ?? { room: room.id, size: [4, 3.5, 2.5], objects: [], lights: [] };
  return { ...placed, objects: placed.objects.filter((block) => block.kind !== "screen") };
}

/** The view saves nothing, so `screen: false` hides the screen of the room. */
export function roomView(room: Room, layouts: Layouts, signal: AbortSignal, screen = true): HTMLElement {
  const host = element("div", "dreamview-room");
  const stage = screen
    ? (stageOf(layouts, room.id) ?? { room: room.id, size: [4, 3.5, 2.5], objects: [], lights: [] })
    : withoutScreen(layouts, room);
  const devices = room.devices.map(
    (id) => layouts.fixtures.find((d) => d.id === id) ?? { id, name: null, sku: null, family: null, category: null, length: null, chain: null },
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
