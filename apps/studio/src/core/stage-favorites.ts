// The favorite Stage scenes, for Home and the menu bar panel. The flag lives in the scene file.

import { type Player, library, loadScene, pause, play, playScene, readState, running } from "./library.ts";
import { saveScene, scene } from "./stage.ts";
import { type BasicScene, basicScenes, clearActiveScene, loadBasicScenes } from "./basic-scenes.ts";

export interface StageFavorite {
  /** `null` for a scene with no track. */
  track: string | null;
  id: string;
  name: string;
  /** The room ID. */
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

/** Read the library again. A read that fails keeps the list as it is. */
export async function loadStageFavorites(): Promise<void> {
  const names = await library();
  current = [
    ...names.tracks.flatMap((track) =>
      track.scenes.filter((item) => item.favorite).map((item) => ({ track: track.id, id: item.id, name: item.name, room: item.room })),
    ),
    ...names.scenes.filter((item) => item.favorite).map((item) => ({ track: null, id: item.id, name: item.name, room: item.room })),
  ];
  changes.dispatchEvent(new Event("favorites"));
}

/** Write `favorite` in the scene file. The rest of the file stays as it is. */
export async function setStageFavorite(track: string | null, id: string, favorite: boolean): Promise<void> {
  const data = await scene(track, id);
  await saveScene(track, id, { ...data, favorite });
}

/** The player holds `item`. */
export function holdsStage(player: Player | null, item: StageFavorite): boolean {
  return running(player) && player.track === item.track && player.scene === item.id;
}

/** Play `item`. When the player holds it, pause the scene that plays or resume the scene that waits. */
export async function pressStageScene(item: StageFavorite): Promise<Player> {
  const now = await readState();
  if (holdsStage(now, item)) {
    if (now.state === "playing") return pause();
    if (now.state === "paused") return play();
  }
  clearActiveScene();
  if (item.track !== null) return playScene(item.track, item.id);
  await loadScene(null, item.id);
  return play();
}

/** Read the basic scenes and the Stage scenes again. A read that fails keeps the list as it is. */
export function loadFavorites(): void {
  loadBasicScenes().catch(() => null);
  loadStageFavorites().catch(() => null);
}

/** The basic scenes that the user marked as favorite. */
export const favoriteScenes = (): BasicScene[] => basicScenes().filter((item) => item.favorite === true);
