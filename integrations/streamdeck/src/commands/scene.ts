import { type Scene, holder, keyOf, ofPlayer, readPlayer, shows } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { check } from "./outcome.ts";

export const findScene = (studio: Studio, key: string): Scene | undefined => studio.scenes.find((scene) => keyOf(scene) === key);

/** As a click on its card in Studio: a second press pauses or resumes a scene that the player holds. */
export async function playScene(studio: Studio, key: string): Promise<void> {
  const scene = findScene(studio, key);
  if (scene === undefined) throw new Error("the scene is gone");
  if (scene.kind === "basic") {
    // The server pauses or resumes the track of the active scene.
    check(await studio.request("POST", `/basic-scenes/${encodeURIComponent(scene.id)}/play`, { transition: true }));
    return;
  }
  const players = await studio.readPlayers();
  const held = shows(scene, studio.active, players) ? holder(scene, players) : undefined;
  if (held !== undefined) {
    await studio.request("POST", `/player/${held.state === "playing" ? "pause" : "play"}${ofPlayer(held)}`, {});
    return;
  }
  await studio.request("PUT", "/basic-scenes/active", { id: null });
  const { id, track } = scene;
  const loaded = await studio.request("POST", "/player/load", track === null ? { scene: id } : { track, scene: id });
  await studio.request("POST", `/player/play${ofPlayer(readPlayer(loaded))}`, {});
}
