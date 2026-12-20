// The two ways to give a strip its shape: draw it in the view, or trace it from a photo.

import "../tiles.css";
import { openTrace } from "./open.ts";
import { startDrawing } from "../draw.ts";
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

/** Two tiles in the look of the block types. */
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
