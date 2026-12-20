// The group of the light page while the user draws a strip: the mode of the lines, what is drawn, and the end.

import { drawn, endDrawing, setStraight, undoPoint } from "./draw.ts";
import { state } from "./model.ts";
import { group, line } from "../../../components/line/line.ts";
import { seg } from "../../../components/seg/seg.ts";
import { help } from "../../../components/help/help.ts";
import { iconButton } from "../../../components/button/button.ts";
import { UNDO } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

const metres = (v: number): string => (Math.round(v * 10) / 10).toFixed(1);

export function drawingGroup(): HTMLElement | null {
  const d = state.drawing;
  const now = drawn();
  if (!d || !now) return null;
  const mode = seg({
    label: t("stage.draw.mode"),
    choices: [
      { value: "straight", label: t("stage.draw.straight") },
      { value: "free", label: t("stage.draw.free") },
    ],
    value: d.straight ? "straight" : "free",
    change: (v) => {
      setStraight(v === "straight");
    },
  });
  const undo = iconButton(UNDO, t("stage.draw.undo"));
  undo.disabled = d.path.length === 0;
  undo.addEventListener("click", undoPoint);
  const done = now.length === null ? t("stage.draw.done", { done: metres(now.done) }) : t("stage.draw.of", { done: metres(now.done), length: metres(now.length) });
  const end = element("button", "button primary", t("stage.draw.end"));
  end.type = "button";
  end.addEventListener("click", () => {
    endDrawing();
  });
  const foot = element("div", "stage-draw-actions");
  foot.append(end);
  return group(
    { title: t("stage.group.place"), actions: [help(t("stage.draw.help")), undo] },
    line(t("stage.draw.mode"), mode.node),
    element("p", "stage-draw-length", d.path.length === 0 ? t("stage.draw.start") : done),
    foot,
  );
}
