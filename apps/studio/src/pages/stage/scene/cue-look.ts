// What the timeline shows of a cue: a swatch of its look, and a short text.

import type { Cue, CueSet } from "../../../core/stage.ts";
import { type LightScene, keptScenes } from "../../../core/light-scenes.ts";
import { t } from "../../../core/i18n.ts";
import { white } from "../../../components/light/white.ts";

/** A gradient of more stops than this costs more than it shows. */
const STOPS = 12;

const gradient = (colors: string[]): string => {
  const step = Math.max(1, Math.ceil(colors.length / STOPS));
  const kept = colors.filter((_, index) => index % step === 0);
  return kept.length === 1 ? (kept[0] ?? "") : `linear-gradient(90deg, ${kept.join(", ")})`;
};

/** The scene of `set` in the list that the browser keeps for `light`, by code or by name. */
export function sceneOf(set: CueSet, light: string | undefined): LightScene | undefined {
  if (set.scene === undefined || light === undefined) return undefined;
  return keptScenes(light)?.find((scene) => String(scene.code) === set.scene || scene.name === set.scene);
}

/** The light that names the scenes of `cue`: its first light, else the first light of the room. */
export const nameLight = (cue: Cue, room: string[]): string | undefined => cue.only?.[0] ?? room[0];

/** The CSS background of the look of `set`, black for power off, or `null` when the cue sets no look. */
export function swatch(set: CueSet, light: string | undefined): string | null {
  if (set.power === false) return "#000";
  if (set.color !== undefined) return set.color;
  if (set.color_temp !== undefined) return white(set.color_temp);
  if (set.draw !== undefined) return gradient(set.draw);
  if (set.segment !== undefined) return "colors" in set.segment ? gradient(set.segment.colors) : set.segment.color;
  if (set.scene === undefined) return null;
  const scene = sceneOf(set, light);
  const tone = scene?.tones.find((item) => item.hue === (set.hue ?? 0)) ?? scene?.tones[0];
  return tone && tone.colors.length > 0 ? gradient(tone.colors) : null;
}

function lookText(set: CueSet, light: string | undefined): string | null {
  if (set.color !== undefined) return set.color;
  if (set.color_temp !== undefined) return `${set.color_temp} K`;
  if (set.segment !== undefined) return t("panel.tab.zones");
  if (set.draw !== undefined) return t("panel.tab.draw");
  if (set.scene !== undefined) return sceneOf(set, light)?.name ?? set.scene;
  return null;
}

/** The label of the cue, else what it sets. */
export function cueText(cue: Cue, light: string | undefined): string {
  if (cue.label !== undefined && cue.label !== "") return cue.label;
  const { set } = cue;
  const parts = [
    set.power === undefined ? null : t(set.power ? "stage.cue.on" : "stage.cue.off"),
    set.brightness === undefined ? null : `${set.brightness}%`,
    lookText(set, light),
    set.gradient === undefined ? null : t(set.gradient ? "stage.cue.gradient.on" : "stage.cue.gradient.off"),
  ];
  const text = parts.filter((part) => part !== null).join(" · ");
  return text === "" ? t("stage.cue") : text;
}
