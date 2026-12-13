// The favorite Stage scenes, for Home and the menu bar panel. The flag lives in the scene file.

import { type Player, loadScene, pause, play, playScene, readState, running, sharedLibrary, targetOf } from "./library.ts";
import { saveScene, scene } from "./stage.ts";
import { type BasicScene, basicScenes, clearActiveScene, loadBasicScenes } from "./basic-scenes.ts";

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

export function holdsStage(player: Player | null, item: StageFavorite): boolean {
  return running(player) && player.track === item.track && player.scene === item.id;
}

/** Play `item`. When the player holds it, pause the scene that plays or resume the scene that waits. */
export async function pressStageScene(item: StageFavorite): Promise<Player> {
  const target = { room: item.room };
  const now = await readState(target);
  if (holdsStage(now, item)) {
    if (now.state === "playing") return pause(target);
    if (now.state === "paused") return play(target);
  }
  clearActiveScene();
  if (item.track !== null) return playScene(item.track, item.id);
  // A scene with no track stops the track that plays. This differs on purpose from a pad, which mixes it over the track.
  return play(targetOf(await loadScene(null, item.id)));
}

/** Read the basic scenes and the Stage scenes again. A read that fails keeps the list as it is. */
export function loadFavorites(): void {
  loadBasicScenes().catch(() => null);
  loadStageFavorites().catch(() => null);
}

export const favoriteScenes = (): BasicScene[] => basicScenes().filter((item) => item.favorite === true);
