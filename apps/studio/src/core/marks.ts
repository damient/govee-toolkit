// What the card of a scene or a track shows. Library, Home, Pads, the tray panel and the player bar read it here.

import { type BasicScene, activeScene, basicScenes, holdsTrack as holdsSceneTrack, showsScene } from "./basic-scenes.ts";
import { type Player, running } from "./library.ts";

export interface Mark {
  /** The card is what plays. */
  active: boolean;
  /** The player holds the audio of the card, and plays it. */
  playing: boolean;
  /** The player holds the audio of the card, and waits. */
  paused: boolean;
}

export const NO_MARK: Mark = { active: false, playing: false, paused: false };

const marked = (active: boolean, held: boolean, player: Player | null): Mark => ({
  active,
  playing: held && player?.state === "playing",
  paused: held && player?.state === "paused",
});

/** The active basic scene, when it plays `track`: its card takes the mark, not the card of the track. */
export function sceneOfTrack(track: string): BasicScene | undefined {
  const id = activeScene();
  return basicScenes().find((scene) => scene.id === id && scene.track === track);
}

/** The player holds `track` alone, or under a Stage scene with no track, and no basic scene claims it. */
export function holdsTrack(player: Player | null, track: string): player is Player {
  return running(player) && ((player.track === track && player.scene === null) || player.under === track) && sceneOfTrack(track) === undefined;
}

export function trackMark(player: Player | null, track: string): Mark {
  const held = holdsTrack(player, track);
  return marked(held, held, player);
}

/** A scene with music stops being active when its track stops. */
export function basicMark(scene: BasicScene, player: Player | null): Mark {
  const active = showsScene(scene, player);
  return marked(active, active && holdsSceneTrack(scene, player), player);
}

/** A basic scene that plays takes the mark from the Stage scene. `track` is `null` for a scene with no music. */
export function stageMark(player: Player | null, track: string | null, scene: string): Mark {
  const held = activeScene() === null && running(player) && player.track === track && player.scene === scene;
  return marked(held, held, player);
}
