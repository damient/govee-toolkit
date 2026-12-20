// The lens of a camera as a phone names it: a focal length in mm, 35 mm equivalent, and a zoom over the main lens.
// The file keeps `fov`, the vertical field of view in degrees, so the same focal length gives another `fov` in each frame.

import type { Block } from "../../../core/stage.ts";
import { seg } from "../../../components/seg/seg.ts";
import { checkpoint, changed } from "./model.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";
import { clamp } from "../../../core/math.ts";

export const FOV = 60;
const FOV_RANGE = [10, 150] as const;
/** The diagonal of a 36 x 24 mm frame, which a 35 mm equivalent focal length refers to. */
const DIAGONAL = Math.hypot(36, 24);
/** The focal length of the main lens of a phone, in mm: the 1× zoom. */
export const MAIN = 26;
const ZOOMS = ["0.5", "1", "2"] as const;
type Zoom = (typeof ZOOMS)[number];
const RAD = Math.PI / 180;

/** Hears a change of lens from the bar. The scene keeps the lens, the room editor does not need it. */
let heard: ((o: Block) => void) | null = null;

export function onLens(run: (o: Block) => void, signal: AbortSignal): void {
  heard = run;
  signal.addEventListener("abort", () => {
    if (heard === run) heard = null;
  });
}

/** The width over the height of the frame: 16:9, or 9:16 upright. */
export const ratioOf = (o: Block): number => (o.portrait ? 9 / 16 : 16 / 9);

/** The height of the frame over its diagonal. */
const heightShare = (ratio: number): number => 1 / Math.hypot(ratio, 1);

const clampFov = (fov: number): number => clamp(fov, FOV_RANGE);

export function fovOfFocal(mm: number, ratio: number): number {
  return clampFov(Math.round((20 * Math.atan((DIAGONAL * heightShare(ratio)) / (2 * mm))) / RAD) / 10);
}

export function focalOf(o: Block): number {
  return (DIAGONAL * heightShare(ratioOf(o))) / (2 * Math.tan(((o.fov ?? FOV) * RAD) / 2));
}

/** A new camera takes the 1× zoom. */
export function mainLens(o: Block): void {
  o.fov = fovOfFocal(MAIN, ratioOf(o));
}

/** A change of frame keeps the focal length. */
function setFrame(o: Block, portrait: boolean): void {
  const mm = focalOf(o);
  if (portrait) o.portrait = true;
  else delete o.portrait;
  o.fov = fovOfFocal(mm, ratioOf(o));
}

/** The focal length in mm. Each input changes the camera. */
function focalField(lens: () => Block | null): { focal: HTMLElement; input: HTMLInputElement } {
  const focal = element("label", "stage-focal");
  const input = element("input", "");
  Object.assign(input, { type: "number", min: "1", step: "1" });
  input.setAttribute("aria-label", t("stage.camera.focal"));
  input.addEventListener("focus", () => {
    checkpoint();
  });
  input.addEventListener("input", () => {
    const o = lens();
    const v = Number(input.value);
    if (!o || input.value === "" || !Number.isFinite(v) || v < 1) return;
    o.fov = fovOfFocal(v, ratioOf(o));
    changed({ panel: false });
    heard?.(o);
  });
  focal.append(input, element("span", "", "mm"));
  return { focal, input };
}

/** The bar of a camera view: the frame, the zoom and the focal length in mm. Hidden on the other looks. */
export function lensBar(lens: () => Block | null): { node: HTMLElement; sync: () => void } {
  const node = element("div", "stage-lens");
  const edit = (apply: (o: Block) => void): void => {
    const o = lens();
    if (!o) return;
    checkpoint();
    apply(o);
    changed();
    heard?.(o);
  };
  const frame = seg<"wide" | "tall">({
    label: t("stage.camera.frame"),
    choices: [
      { value: "wide", label: "16:9" },
      { value: "tall", label: "9:16" },
    ],
    value: "wide",
    change: (f) => {
      edit((o) => {
        setFrame(o, f === "tall");
      });
    },
  });
  const zoom = seg<Zoom | "">({
    label: t("stage.camera.zoom"),
    choices: ZOOMS.map((z) => ({ value: z, label: `${z}×` })),
    value: "",
    change: (z) => {
      edit((o) => {
        o.fov = fovOfFocal(MAIN * Number(z), ratioOf(o));
      });
    },
  });
  const { focal, input } = focalField(lens);
  node.append(frame.node, zoom.node, focal);
  const sync = (): void => {
    const o = lens();
    node.hidden = !o;
    if (!o) return;
    const mm = Math.round(focalOf(o));
    frame.set(o.portrait ? "tall" : "wide");
    zoom.set(ZOOMS.find((z) => Math.round(MAIN * Number(z)) === mm) ?? "");
    if (document.activeElement !== input) input.value = String(mm);
  };
  return { node, sync };
}
