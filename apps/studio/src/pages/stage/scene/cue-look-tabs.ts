// The Look of a cue, with the tabs of the panel of Home: the color and the
// white, the zones or the drawing, and the scenes of the device with their
// hue turn. A pick sets the one Look key of the cue.

import "../../home/panel/panel.css";
import { BASE, ColorPart, DRAW_BASE, WHITE } from "../../home/panel/color.ts";
import { BRUSH, PALETTE } from "../../../components/icon/icon.ts";
import { type Change, NONE, type Status } from "../../../core/control.ts";
import type { CueSet } from "../../../core/stage.ts";
import { type Marks, type Shown, tabOf } from "../../../core/shown.ts";
import { type Tab, tabs } from "../../home/panel/tabs.ts";
import type { Common } from "./cue-lights.ts";
import { element } from "../../../core/dom.ts";
import { scenesTab } from "../../home/panel/scene-list.ts";
import { t } from "../../../core/i18n.ts";
import { whiteSlider } from "../../home/panel/fields.ts";
import { zonesPart } from "../../home/panel/zones.ts";

/** A LED or a zone that the cue does not paint. */
const UNLIT = "#000000";

/** The Look keys of a cue: one of them at most. */
export const LOOK_KEYS = ["color", "color_temp", "segment", "draw", "scene", "hue"] as const;

/** What the look of `set` shows, for the marks of the tabs. */
export function shownOfSet(set: CueSet): Shown | null {
  if (set.draw !== undefined || set.segment !== undefined) return { kind: "draw" };
  if (set.scene !== undefined) return { kind: "scene", code: set.scene, hue: set.hue ?? 0 };
  if (set.color_temp !== undefined) return { kind: "white", kelvin: set.color_temp };
  if (set.color !== undefined) return { kind: "color", hex: set.color };
  return null;
}

/** A status that holds only what `whiteSlider` reads. */
const whiteStatus = (bounds: [number, number], kelvin: number | undefined): Status => ({
  on: null,
  brightness: null,
  color: null,
  kelvin: kelvin ?? null,
  range: null,
  features: { ...NONE, colorTemp: bounds },
  drawing: null,
  scene: null,
  hue: null,
  music: null,
});

/** `look` replaces the Look keys of the cue with `next`. */
type SetLook = (next: CueSet) => void;

function colorPane(set: CueSet, common: Common, look: SetLook, fail: (failure: unknown) => void, marks: Marks[]): Tab | null {
  const bounds = common.colorTemp;
  const white =
    bounds === null
      ? null
      : whiteSlider(whiteStatus(bounds, set.color_temp), (kelvin) => {
          look({ color_temp: kelvin });
        });
  const pane = element("div", "panel-pane");
  if (common.color) {
    const lit = set.color !== undefined || set.color_temp !== undefined;
    const pick = (hex: string): void => {
      look({ color: hex });
    };
    const part = new ColorPart(set.color ?? WHITE, pick, fail, white, false, BASE, lit);
    marks.push({
      show: (shown) => {
        part.follow(shown);
      },
    });
    pane.append(part.node);
  } else if (white === null) return null;
  else pane.append(white.row);
  return { id: "color", icon: PALETTE, label: t("panel.tab.color"), node: pane };
}

/** The zones of `segment`, or the LEDs of `draw` when every light draws. */
function drawPane(set: CueSet, common: Common, look: SetLook, fail: (failure: unknown) => void): Tab | null {
  const leds = common.draw !== null;
  const count = common.draw?.cells ?? common.segments;
  if (count === null) return null;
  const from = leds ? set.draw : set.segment !== undefined && "colors" in set.segment ? set.segment.colors : undefined;
  const kept = { colors: Array.from({ length: count }, (_, i): string | null => from?.[i] ?? null), gradient: false };
  let before: (string | null)[] | null = null;
  const paint = (hex: string): void => {
    const picked = zones.selected();
    if (picked.length === 0) return;
    kept.colors = (before ?? kept.colors).map((color, cell) => (picked.includes(cell) ? hex : color));
    const colors = kept.colors.map((color) => color ?? UNLIT);
    look(leds ? { draw: colors } : { segment: { colors } });
    zones.draw();
  };
  const brush = new ColorPart(WHITE, paint, fail, null, false, DRAW_BASE);
  const zones = zonesPart(kept, { leds, columns: common.draw?.grid?.[0] ?? null }, {
    begin: () => {
      before = [...kept.colors];
    },
    changed: () => {
      paint(brush.color());
    },
    end: () => {
      before = null;
    },
  });
  const pane = element("div", "panel-pane");
  pane.append(brush.node, zones.node);
  return { id: "draw", icon: BRUSH, label: t(leds ? "panel.tab.draw" : "panel.tab.zones"), node: pane };
}

/** The tabs of the Look, or `null` when the lights of the cue take no look. */
export function lookTabs(set: CueSet, common: Common, look: SetLook, fail: (failure: unknown) => void): HTMLElement | null {
  const marks: Marks[] = [];
  // The marks follow each pick: a pick in one tab clears the others.
  const marked: SetLook = (next) => {
    look(next);
    for (const mark of marks) mark.show(shownOfSet(next));
  };
  const panes = [colorPane(set, common, marked, fail, marks), drawPane(set, common, marked, fail)].filter((tab) => tab !== null);
  if (common.scenes !== null) {
    const run = (change: Change): Promise<void> => {
      if (change.scene !== undefined) marked(change.hue === undefined ? { scene: change.scene } : { scene: change.scene, hue: change.hue });
      return Promise.resolve();
    };
    const scenes = scenesTab(common.scenes, shownOfSet(set), run, fail);
    marks.push(scenes);
    panes.push(scenes);
  }
  if (panes.length === 0) return null;
  return tabs(panes, tabOf(shownOfSet(set)), t("panel.tabs")).node;
}
