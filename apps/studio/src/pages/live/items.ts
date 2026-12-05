// What a pad can play: the basic scenes, the Stage scenes and the tracks of the Library.

import { type BasicScene, loadBasicScenes } from "../../core/basic-scenes.ts";
import { type Found, type Room, devices, labelOf, rooms } from "../../core/api.ts";
import { type Library, library } from "../../core/library.ts";
import type { Pad, PadKind } from "../../core/live.ts";
import { sceneArt, seededArt } from "../../components/scene-art/scene-art.ts";
import { t } from "../../core/i18n.ts";

export interface Catalog {
  basic: readonly BasicScene[];
  library: Library;
  rooms: Room[];
  lights: Found[];
}

/** What a pad plays, with its name and its picture. */
export interface Item {
  target: Omit<Pad, "at">;
  name: string;
  meta: string;
  art: () => HTMLElement;
}

const time = (seconds: number): string => {
  const whole = Math.round(seconds);
  return `${String(Math.floor(whole / 60))}:${String(whole % 60).padStart(2, "0")}`;
};

/** The Library, the basic scenes and the names of the rooms and the lights. A list that does not load stays empty. */
export async function loadCatalog(): Promise<Catalog> {
  const [shelf, basic, list, lights] = await Promise.all([
    library(),
    loadBasicScenes().catch(() => []),
    rooms().catch(() => []),
    devices().catch(() => []),
  ]);
  return { basic, library: shelf, rooms: list, lights };
}

export function lightName(catalog: Catalog, id: string): string {
  const found = catalog.lights.find((light) => light.id === id);
  return found === undefined ? id : labelOf(found);
}

function basicItems(catalog: Catalog): Item[] {
  return catalog.basic.map((scene) => ({
    target: { kind: "basic", scene: scene.id },
    name: scene.name,
    meta: scene.track === undefined ? t("live.kind.basic") : `${t("live.kind.basic")} · ${t("scene.music")}`,
    art: () => sceneArt(scene),
  }));
}

function stageItems(catalog: Catalog): Item[] {
  const room = (id: string): string => catalog.rooms.find((item) => item.id === id)?.name ?? id;
  const usable = catalog.library.tracks.filter((track) => track.error === null);
  const ofTracks = usable.flatMap((track) =>
    track.scenes
      .filter((scene) => scene.error === null)
      .map((scene): Item => ({
        target: { kind: "stage", track: track.id, scene: scene.id },
        name: scene.name,
        meta: `${track.title} · ${room(scene.room)}`,
        art: () => seededArt(track.id + scene.id),
      })),
  );
  const alone = catalog.library.stageScenes
    .filter((scene) => scene.error === null)
    .map((scene): Item => ({
      target: { kind: "stage", scene: scene.id },
      name: scene.name,
      meta: `${t("stage.nomusic")} · ${room(scene.room)}`,
      art: () => seededArt(scene.id),
    }));
  return [...ofTracks, ...alone];
}

function trackItems(catalog: Catalog): Item[] {
  return catalog.library.tracks
    .filter((track) => track.error === null)
    .map((track) => ({
      target: { kind: "track", track: track.id },
      name: track.title,
      meta: `${t("live.kind.track")} · ${time(track.duration)}`,
      art: () => seededArt(track.id),
    }));
}

/** Every item of one kind, in the order of the Library. */
export function itemsOf(catalog: Catalog, kind: PadKind): Item[] {
  if (kind === "basic") return basicItems(catalog);
  return kind === "stage" ? stageItems(catalog) : trackItems(catalog);
}

export const sameTarget = (a: Omit<Pad, "at">, b: Omit<Pad, "at">): boolean =>
  a.kind === b.kind && (a.scene ?? null) === (b.scene ?? null) && (a.track ?? null) === (b.track ?? null);

/** The item of `pad`, or `null` when the Library holds it no more. */
export function itemOf(catalog: Catalog, pad: Pad): Item | null {
  return itemsOf(catalog, pad.kind).find((item) => sameTarget(item.target, pad)) ?? null;
}
