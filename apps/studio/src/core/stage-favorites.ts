// The favorite Stage scenes, for Home and the menu bar panel. The flag lives in the scene file.

import { type Player, pressScene, sharedLibrary } from "./library.ts";
import { saveScene, scene } from "./stage.ts";
import { type BasicScene, basicScenes, forgetActiveScene, loadBasicScenes } from "./basic-scenes.ts";

export interface StageFavorite {
  /** `null` for a scene with no track. */
  track: string | null;
  id: string;
  name: string;
  room: string;
}

let current: StageFavorite[] = [];
const changes = new EventTarget();

export function stageFavorites(): readonly StageFavorite[] {
  return current;
}

/** `listener` runs after each read of the list. Answer the function that stops it. */
export function onStageFavorites(listener: () => void): () => void {
  changes.addEventListener("favorites", listener);
  return () => {
    changes.removeEventListener("favorites", listener);
  };
}

export async function loadStageFavorites(): Promise<void> {
  const names = await sharedLibrary();
  current = [
    ...names.tracks.flatMap((track) =>
      track.scenes.filter((item) => item.favorite).map((item) => ({ track: track.id, id: item.id, name: item.name, room: item.room })),
    ),
    ...names.scenes.filter((item) => item.favorite).map((item) => ({ track: null, id: item.id, name: item.name, room: item.room })),
  ];
  changes.dispatchEvent(new Event("favorites"));
}

export async function setStageFavorite(track: string | null, id: string, favorite: boolean): Promise<void> {
  const data = await scene(track, id);
  await saveScene(track, id, { ...data, favorite });
}

/** A scene with no track stops the track that plays. This differs on purpose from a pad, which mixes it over the track. */
export async function pressStageScene(item: StageFavorite): Promise<Player> {
  const player = await pressScene(item.track, item.id);
  forgetActiveScene();
  return player;
}

/** Read the basic scenes and the Stage scenes again. A read that fails keeps the list as it is. */
export function loadFavorites(): void {
  loadBasicScenes().catch(() => null);
  loadStageFavorites().catch(() => null);
}

export const favoriteScenes = (): BasicScene[] => basicScenes().filter((item) => item.favorite === true);
