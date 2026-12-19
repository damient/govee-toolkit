// The side panel while the user draws a strip: what is drawn, the marks passed, and the buttons that end the drawing.

import { drawn, endDrawing, undoPoint } from "./draw.ts";
import { openTrace } from "./trace/trace.ts";
import { label, state } from "./model.ts";
import { help } from "../../../components/help/help.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

const metres = (v: number): string => (Math.round(v * 10) / 10).toFixed(1);

function button(text: string, run: () => void, primary = false): HTMLButtonElement {
  const b = element("button", primary ? "button primary" : "button", text);
  b.type = "button";
  b.addEventListener("click", run);
  return b;
}

export function drawingSection(): HTMLElement | null {
  const d = state.drawing;
  const now = drawn();
  if (!d || !now) return null;
  const box = element("section", "stage-section");
  const head = element("div", "stage-section-head");
  head.append(element("h2", "stage-section-title", label(d.id)), help(t("stage.draw.help")));
  const done = now.length === null ? t("stage.draw.done", { done: metres(now.done) }) : t("stage.draw.of", { done: metres(now.done), length: metres(now.length) });
  const lines = [element("p", "stage-draw-length", d.path.length === 0 ? t("stage.draw.start") : done)];
  if (now.marks !== null && d.path.length > 0) lines.push(element("p", "stage-draw-marks", t("stage.draw.marks", { n: String(now.marks) })));
  const row = element("div", "stage-draw-actions");
  const photo = button(t("stage.trace.open"), () => {
    endDrawing(false);
    void openTrace(d.id);
  });
  row.append(button(t("stage.draw.undo"), undoPoint), photo, button(t("stage.draw.end"), () => {
    endDrawing();
  }, true));
  box.append(head, ...lines, row);
  return box;
}
