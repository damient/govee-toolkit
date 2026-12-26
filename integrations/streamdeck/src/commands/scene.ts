import { type Scene, keyOf } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { check } from "./outcome.ts";

export const findScene = (studio: Studio, key: string): Scene | undefined => studio.scenes.find((scene) => keyOf(scene) === key);

/** As a click on its card in Studio: a second press pauses or resumes a scene that the player holds. */
export async function playScene(studio: Studio, key: string): Promise<void> {
  const scene = findScene(studio, key);
  if (scene === undefined) throw new Error("the scene is gone");
  if (scene.kind === "basic") {
    check(await studio.request("POST", `/basic-scenes/${encodeURIComponent(scene.id)}/play`, { transition: true }));
    return;
  }
  await studio.request("POST", "/player/press", { track: scene.track, scene: scene.id });
}
