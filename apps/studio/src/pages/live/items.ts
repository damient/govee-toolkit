// What a pad can play: the actions, and the basic scenes, the Stage scenes and the tracks of the Library.

import { type BasicScene, loadBasicScenes } from "../../core/basic-scenes.ts";
import { type Found, type Room, devices, labelOf, rooms } from "../../core/api.ts";
import { type Library, library } from "../../core/library.ts";
import { status } from "../../core/control.ts";
import { ACTIONS, type Pad, type PadAction, type PadKind } from "../../core/live.ts";
import { sceneArt, seededArt } from "../../components/scene-art/scene-art.ts";
import { clock } from "../../core/time.ts";
import { element } from "../../core/dom.ts";
import { type Key, t } from "../../core/i18n.ts";
import { PAUSE, PLAY, POWER, STOP, icon } from "../../components/icon/icon.ts";

export interface Catalog {
  basic: readonly BasicScene[];
  library: Library;
  rooms: Room[];
  lights: Found[];
  /** The IDs of the lights that answer a status read. The read runs in the background, as Home reads its cards. */
  reached: Promise<string[]>;
}

/** What a pad plays, with its name and its picture. */
export interface Item {
  target: Omit<Pad, "at">;
  name: string;
  meta: string;
  art: () => HTMLElement;
}

/** A light that does not answer stays out: the server spends a scan on a light that it does not know. */
async function reach(lights: Found[]): Promise<string[]> {
  const states = await Promise.all(lights.map((light) => status(light.id).catch(() => null)));
  return lights.filter((_, index) => states[index] !== null && states[index] !== undefined).map((light) => light.id);
}

/** The Library, the basic scenes and the names of the rooms and the lights. A list that does not load stays empty. */
export async function loadCatalog(): Promise<Catalog> {
  const [shelf, basic, list, lights] = await Promise.all([
    library(),
    loadBasicScenes().catch(() => []),
    rooms().catch(() => []),
    devices().catch(() => []),
  ]);
  return { basic, library: shelf, rooms: list, lights, reached: reach(lights) };
}

/** Read again the part of `old` that the change `what` touched. `all` reads the whole catalog. */
export async function refreshCatalog(old: Catalog, what: string): Promise<Catalog> {
  if (what === "library") return { ...old, library: await library() };
  if (what === "rooms") return { ...old, rooms: await rooms() };
  if (what === "devices") {
    const lights = await devices();
    return { ...old, lights, reached: reach(lights) };
  }
  return loadCatalog();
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
  const alone = catalog.library.scenes
    .filter((scene) => scene.error === null)
    .map((scene): Item => ({
      target: { kind: "stage", scene: scene.id },
      name: scene.name,
      meta: `${t("stage.nomusic")} · ${room(scene.room)}`,
      art: () => seededArt(scene.id),
    }));
  return [...ofTracks, ...alone];
}

/** The name, the line under it and the icon of each action. */
const ACTION: Record<PadAction, [Key, Key, string]> = {
  on: ["panel.on", "live.action.lights", POWER],
  off: ["panel.off", "live.action.lights", POWER],
  pause: ["player.pause", "live.action.player", PAUSE],
  stop: ["player.stop", "live.action.player", STOP],
};

function actionArt(action: PadAction): HTMLElement {
  const node = element("span", `scene-art live-action ${action}`);
  node.append(icon(ACTION[action][2]));
  // The Pause pad resumes a paused player: it shows Play then.
  if (action === "pause") node.append(icon(PLAY));
  return node;
}

function actionItems(): Item[] {
  return ACTIONS.map((action) => ({
    target: { kind: "action", action },
    name: t(ACTION[action][0]),
    meta: t(ACTION[action][1]),
    art: () => actionArt(action),
  }));
}

function trackItems(catalog: Catalog): Item[] {
  return catalog.library.tracks
    .filter((track) => track.error === null)
    .map((track) => ({
      target: { kind: "track", track: track.id },
      name: track.title,
      meta: `${t("live.kind.track")} · ${clock(track.duration)}`,
      art: () => seededArt(track.id),
    }));
}

/** Every item of one kind, in the order of the Library. */
export function itemsOf(catalog: Catalog, kind: PadKind): Item[] {
  if (kind === "action") return actionItems();
  if (kind === "basic") return basicItems(catalog);
  return kind === "stage" ? stageItems(catalog) : trackItems(catalog);
}

export const sameTarget = (a: Omit<Pad, "at">, b: Omit<Pad, "at">): boolean =>
  a.kind === b.kind && (a.scene ?? null) === (b.scene ?? null) && (a.track ?? null) === (b.track ?? null) && (a.action ?? null) === (b.action ?? null);

/** The item of `pad`, or `null` when the Library holds it no more. */
export function itemOf(catalog: Catalog, pad: Pad): Item | null {
  return itemsOf(catalog, pad.kind).find((item) => sameTarget(item.target, pad)) ?? null;
}
