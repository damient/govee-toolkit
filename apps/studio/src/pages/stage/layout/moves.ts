import type { Block, Placed, Vec3 } from "../../../core/stage.ts";
import { changed, checkpoint, device, round, shape, state } from "../../../components/room-view/model.ts";
import { count, links, rotateChain, straight, tilt } from "../../../components/room-view/strip.ts";
import { chainOf, row as lineUp } from "../../../components/room-view/flood.ts";
import { spin, tip } from "../../../components/room-view/lamp.ts";
import { hasFront, kindOf } from "../../../components/room-view/furniture.ts";
import { isCamera } from "../../../components/room-view/camera.ts";
import { turnFacing } from "../../../components/room-view/tv.ts";
import { turnFronts } from "./orient.ts";
import { FLIP, flip, freeMoves } from "../../../components/room-view/free.ts";
import { element } from "../../../core/dom.ts";
import { iconButton } from "../../../components/button/button.ts";
import { t } from "../../../core/i18n.ts";

const SPIN = "M3 12a9 4.5 0 1 0 9-4.5M14.8 5.2L12 7.5l2.8 2.3";
const TIP = "M12 3a4.5 9 0 1 1-4.5 9M5.2 14.8L7.5 12l2.3 2.8";
const STRAIGHT = "M4 12h16";

function turnBlock(o: Block, vertical: boolean): void {
  const s: Vec3 = [...o.size];
  if (hasFront(o) && !vertical) turnFacing(o);
  if (vertical) {
    o.size = [s[0], s[2], s[1]];
    return;
  }
  o.size = [s[1], s[0], s[2]];
  const shift = (s[0] - s[1]) / 2;
  o.position = [round(Math.max(0, o.position[0] + shift)), round(Math.max(0, o.position[1] - shift)), o.position[2]];
}

function turnLight(l: Placed, vertical: boolean): void {
  if (l.path) {
    const first = links(l.path)[0] ?? [1, 0, 0];
    l.path = rotateChain(l.path, vertical ? tilt(first) : [0, 0, 1]);
  } else if (vertical) tip(l);
  else spin(l);
}

function act(d: string, text: string, run: () => void): HTMLButtonElement {
  const button = iconButton(d, text);
  button.addEventListener("click", () => {
    checkpoint();
    run();
    changed();
  });
  return button;
}

/** The turns and the straighten of the item, as icons. `null` when the item takes none. */
export function moves(item: Block | Placed): HTMLElement | null {
  const row = element("div", "stage-moves");
  const isLight = "device" in item;
  if (isLight && item.free === true && item.path) {
    row.append(...freeMoves(item, act));
    return row;
  }
  const flood = isLight && shape(item.device) === "flood";
  const turns = flood || (!isLight && !isCamera(item)) || (isLight && (item.path !== undefined || shape(item.device) === "lamp"));
  if (turns) {
    const run = (vertical: boolean) => (): void => {
      if (flood) turnFronts(item, vertical);
      else if (isLight) turnLight(item, vertical);
      else turnBlock(item, vertical);
    };
    row.append(act(SPIN, t("stage.turn.flat"), run(false)));
    // A screen, a piece of furniture and a round block stand upright.
    if (isLight || (kindOf(item) === "block" && !item.shape)) row.append(act(TIP, t(flood ? "stage.turn.tilt" : "stage.turn.up"), run(true)));
  }
  const chain = isLight ? chainOf(item.device) : null;
  if (isLight && item.path && chain) {
    row.append(
      act(STRAIGHT, t("stage.straighten"), () => {
        const start = item.path?.[0];
        if (start) item.path = lineUp(start, chain.units, chain.spacing, state.size);
      }),
    );
  }
  const length = isLight ? device(item.device)?.length : null;
  if (isLight && item.path && !chain && shape(item.device) === "strip") {
    row.append(
      act(FLIP, t("stage.free.flip"), () => {
        flip(item);
      }),
    );
  }
  if (isLight && item.path && typeof length === "number") {
    row.append(
      act(STRAIGHT, t("stage.straighten"), () => {
        const start = item.path?.[0];
        if (start) item.path = straight(start, count(length), state.size);
        delete item.along;
      }),
    );
  }
  return row.childElementCount === 0 ? null : row;
}
