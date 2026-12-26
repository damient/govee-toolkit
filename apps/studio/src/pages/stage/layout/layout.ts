import type { Fixture, Stage } from "../../../core/stage.ts";
import type { Room } from "../../../core/api.ts";
import { closeOutside } from "./pick.ts";
import { devicesOf } from "../data.ts";
import { loadOutputs } from "./audio.ts";
import { roomName } from "./name.ts";
import { type Tool, close, on, open, redo, state, undo } from "../../../components/room-view/model.ts";
import { keys, tool } from "../../../components/room-view/keys.ts";
import { REDO, UNDO } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { iconButton } from "../../../components/button/button.ts";
import { layoutShortcuts, shortcutsButton } from "../shortcuts.ts";
import { install } from "../../../components/room-view/input.ts";
import { isoCanvas } from "../../../components/room-view/canvas.ts";
import { normalize } from "../../../components/room-view/lamp.ts";
import { refresh } from "./panel.ts";
import { saver } from "./save.ts";
import { t } from "../../../core/i18n.ts";

const ICONS = {
  select: "M5 3l14 8-6 1.5L10 19z",
  block: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
  group: "M4 8V4h4M11 4h2M16 4h4v4M20 11v2M20 16v4h-4M13 20h-2M8 20H4v-4M4 13v-2",
  left: "M6.3 17.7a8 8 0 1 0 5.7-13.7 8.7 8.7 0 0 0-6 2.4L4 8.5M4 4v4.5h4.5",
  right: "M17.7 17.7a8 8 0 1 1-5.7-13.7 8.7 8.7 0 0 1 6 2.4L20 8.5M20 4v4.5h-4.5",
  fit: "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
};

function bar(rotate: (step: number) => void, fit: () => void): HTMLElement {
  const row = element("div", "stage-toolbar");
  const tools: [Tool, string, string][] = [
    ["select", ICONS.select, t("stage.tool.select")],
    ["block", ICONS.block, t("stage.tool.block")],
    ["group", ICONS.group, t("stage.tool.group")],
  ];
  for (const [name, d, text] of tools) {
    const button = iconButton(d, text);
    button.dataset.tool = name;
    button.addEventListener("click", () => {
      tool(name);
    });
    row.append(button);
  }
  const actions: [string, string, () => void][] = [
    [
      ICONS.left,
      t("stage.view.left"),
      () => {
        rotate(-1);
      },
    ],
    [
      ICONS.right,
      t("stage.view.right"),
      () => {
        rotate(1);
      },
    ],
    [ICONS.fit, t("stage.view.fit"), fit],
    [UNDO, t("stage.undo"), undo],
    [REDO, t("stage.redo"), redo],
  ];
  for (const [index, [d, text, run]] of actions.entries()) {
    if (index === 0 || index === 3) row.append(element("span", "stage-sep"));
    const button = iconButton(d, text);
    button.addEventListener("click", run);
    row.append(button);
  }
  return row;
}

export interface Layout {
  toolbar: HTMLElement;
  save: HTMLButtonElement;
  name: ReturnType<typeof roomName>;
}

export interface Edited {
  /** A room with an empty `id` is new: the first save creates it. */
  room: Room;
  stage: Stage;
  all: Fixture[];
  others: string[];
}

const sameName = (a: string, b: string): boolean => a.localeCompare(b, undefined, { sensitivity: "accent" }) === 0;

/** `saved` gets the room and the layout that the server took. */
export function layout(host: HTMLElement, edited: Edited, signal: AbortSignal, saved: (room: Room, stage: Stage) => void): Layout {
  const { room, stage, all, others } = edited;
  open(stage, devicesOf(room, all), normalize, room.name, room.audio);
  const root = element("div", "stage-layout");
  const area = element("div", "stage-area");
  const side = element("aside", "stage-side");
  root.append(area, side);
  host.append(root);
  const view = isoCanvas(area, signal);
  const toolbar = bar(view.rotate, view.fit);
  toolbar.append(element("span", "stage-sep"), shortcutsButton(layoutShortcuts, signal));
  const save = saver(room, signal, saved);
  const panel = (): void => {
    refresh(side, all);
    for (const button of toolbar.querySelectorAll<HTMLElement>("[data-tool]")) {
      button.setAttribute("aria-pressed", String(button.dataset.tool === state.tool));
    }
  };
  on("render", view.draw);
  on("panel", panel);
  on("save", save.changed);
  signal.addEventListener("abort", close);
  install(view.canvas, signal);
  closeOutside(side, signal);
  keys({ rotate: view.rotate, fit: view.fit }, signal);
  panel();
  loadOutputs(panel);
  view.draw();
  return { toolbar, save: save.button, name: roomName((name) => others.some((other) => sameName(other, name))) };
}
