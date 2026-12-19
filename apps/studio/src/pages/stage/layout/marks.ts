// The marks inside the number fields of the panel: the axis letters, and an icon for each other value.

import type { Mark } from "../../../components/line/line.ts";
import { type Key, t } from "../../../core/i18n.ts";

export const XYZ: readonly Mark[] = [{ text: "x" }, { text: "y" }, { text: "z" }];

const HEIGHT = "M12 4v16M8.5 7.5L12 4l3.5 3.5M8.5 16.5L12 20l3.5-3.5";
const WIDTH = "M4 12h16M7.5 8.5L4 12l3.5 3.5M16.5 8.5L20 12l-3.5 3.5";
/** A turn about the vertical axis: a flat ring. */
const TURN = "M3 12a9 4.5 0 1 0 9-4.5M14.8 5.2L12 7.5l2.8 2.3";
/** A tilt: an upright ring. */
const TILT = "M12 3a4.5 9 0 1 1-4.5 9M5.2 14.8L7.5 12l2.3 2.8";
const SPIN = "M19 12a7 7 0 1 1-2-4.9M19 4v4h-4";
const LEVELS = "M6 4v16M18 4v16M6 9h12M6 15h12";
const WALL = "M8 4v16M16 4v16M10.5 12h3";
const DIAGONAL = "M4 6h16v12H4zM8 15l8-6";

const marked = (path: string, key: Key): Mark => ({ icon: path, name: t(key) });

export const marks = {
  height: (): Mark => marked(HEIGHT, "stage.tree.height"),
  width: (): Mark => marked(WIDTH, "stage.tree.width"),
  turn: (): Mark => marked(TURN, "stage.angle.turn"),
  tilt: (): Mark => marked(TILT, "stage.angle.tilt"),
  spin: (): Mark => marked(SPIN, "stage.angle.spin"),
  levels: (): Mark => marked(LEVELS, "stage.shelf.levels"),
  wall: (): Mark => marked(WALL, "stage.shape.wall"),
  diagonal: (): Mark => marked(DIAGONAL, "stage.screen.diagonal"),
};
