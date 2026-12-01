// The scenes of the room in a select.

import type { Library } from "../../../core/stage.ts";
import { element } from "../../../core/dom.ts";
import type { Pick } from "../paths.ts";
import { t } from "../../../core/i18n.ts";

export type { Pick } from "../paths.ts";

/** A `<track>/<scene>` key: an option holds one string. */
const key = (pick: Pick): string => JSON.stringify([pick.track, pick.scene]);

/** `open` takes the scene that the user picks. */
export function scenePicker(library: Library, room: string, current: Pick | null, open: (pick: Pick | null) => void): HTMLSelectElement {
  const list = element("select", "stage-picker-select");
  list.setAttribute("aria-label", t("stage.scenes"));
  const none = element("option", "", t("stage.scene.placeholder"));
  none.value = "";
  none.disabled = true;
  list.append(none);
  const picks = new Map<string, Pick>();
  const groups = [
    ...library.tracks.map((track) => ({ track: track.id, title: track.title, scenes: track.scenes })),
    { track: null, title: t("stage.nomusic"), scenes: library.scenes },
  ];
  for (const { track, title, scenes: all } of groups) {
    const scenes = all.filter((s) => s.room === room);
    if (scenes.length === 0) continue;
    const group = element("optgroup", "");
    group.label = title;
    for (const scene of scenes) {
      const pick = { track, scene: scene.id };
      picks.set(key(pick), pick);
      const option = element("option", "", scene.name);
      option.value = key(pick);
      group.append(option);
    }
    list.append(group);
  }
  list.disabled = picks.size === 0;
  list.value = current && picks.has(key(current)) ? key(current) : "";
  list.addEventListener("change", () => {
    open(picks.get(list.value) ?? null);
  });
  return list;
}

/** The room has at least one scene. */
export const hasScenes = (library: Library, room: string): boolean =>
  library.scenes.some((s) => s.room === room) || library.tracks.some((track) => track.scenes.some((s) => s.room === room));
