import "../../../../components/room-view/tiles.css";
import { openTrace } from "./open.ts";
import { startDrawing } from "../../../../components/room-view/draw.ts";
import { PHOTO, SQUIGGLE, icon } from "../../../../components/icon/icon.ts";
import { element } from "../../../../core/dom.ts";
import { t } from "../../../../core/i18n.ts";

function tile(path: string, text: string, run: () => void): HTMLButtonElement {
  const b = element("button", "stage-tile");
  b.type = "button";
  b.append(icon(path), element("span", "stage-tile-name", text));
  b.addEventListener("click", run);
  return b;
}

export function shapeTiles(id: string): HTMLElement {
  const row = element("div", "stage-tiles stage-shape-tiles");
  row.append(
    tile(SQUIGGLE, t("stage.draw.open"), () => {
      startDrawing(id);
    }),
    tile(PHOTO, t("stage.trace.open"), () => void openTrace(id)),
  );
  return row;
}
