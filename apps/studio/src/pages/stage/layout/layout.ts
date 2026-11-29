import { type Fixture, type Stage, saveStage } from "../../../core/stage.ts";
import { type Tool, close, current, on, open, redo, state, undo } from "./model.ts";
import { keys, tool } from "./keys.ts";
import { element } from "../../../core/dom.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { iconButton } from "../../setup/room.ts";
import { install } from "./input.ts";
import { isoCanvas } from "./canvas.ts";
import { normalize } from "./lamp.ts";
import { refresh } from "./panel.ts";
import { t } from "../../../core/i18n.ts";

const SAVE_MS = 400;
const RETRY_MS = 1000;

const ICONS = {
  select: "M5 3l14 8-6 1.5L10 19z",
  block: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
  left: "M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11",
  right: "M15 14l5-5-5-5M20 9H9.5a5.5 5.5 0 0 0 0 11H13",
  fit: "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
  undo: "M9 14L4 9l5-5M4 9h11a5 5 0 0 1 0 10h-3",
  redo: "M15 14l5-5-5-5M20 9H9a5 5 0 0 0 0 10h3",
};

/** Write the layout 400 ms after the last change. A failed write tries once more in silence. */
function saver(signal: AbortSignal, saved: (stage: Stage) => void): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const write = async (retry: boolean): Promise<void> => {
    timer = undefined;
    const stage = structuredClone(current());
    try {
      await saveStage(stage);
      saved(stage);
    } catch (error) {
      if (retry) {
        timer = setTimeout(() => void write(false), RETRY_MS);
        return;
      }
      faultToast(error, t("stage.save.failed"));
    }
  };
  // A change that waits when the page goes is written at once.
  signal.addEventListener("abort", () => {
    if (timer === undefined) return;
    clearTimeout(timer);
    void write(false);
  });
  return () => {
    clearTimeout(timer);
    timer = setTimeout(() => void write(true), SAVE_MS);
  };
}

function bar(rotate: (step: number) => void, fit: () => void): HTMLElement {
  const row = element("div", "stage-toolbar");
  const tools: [Tool, string, string][] = [
    ["select", ICONS.select, t("stage.tool.select")],
    ["block", ICONS.block, t("stage.tool.block")],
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
    [ICONS.undo, t("stage.undo"), undo],
    [ICONS.redo, t("stage.redo"), redo],
  ];
  for (const [index, [d, text, run]] of actions.entries()) {
    if (index === 0 || index === 3) row.append(element("span", "stage-sep"));
    const button = iconButton(d, text);
    button.addEventListener("click", run);
    row.append(button);
  }
  return row;
}

/** The 3D editor of a room. `saved` gets each layout that the server took. */
export function layout(host: HTMLElement, stage: Stage, devices: Fixture[], signal: AbortSignal, saved: (stage: Stage) => void): void {
  open(stage, devices, normalize);
  const root = element("div", "stage-layout");
  const area = element("div", "stage-area");
  const side = element("aside", "stage-side");
  root.append(area, side);
  host.append(root);
  const view = isoCanvas(area, signal);
  const toolbar = bar(view.rotate, view.fit);
  area.prepend(toolbar);
  const save = saver(signal, saved);
  const panel = (): void => {
    refresh(side);
    for (const button of toolbar.querySelectorAll<HTMLElement>("[data-tool]")) {
      button.setAttribute("aria-pressed", String(button.dataset.tool === state.tool));
    }
  };
  on("render", view.draw);
  on("panel", panel);
  on("save", save);
  signal.addEventListener("abort", close);
  install(view.canvas, signal);
  keys({ rotate: view.rotate, fit: view.fit }, signal);
  panel();
  view.draw();
}
