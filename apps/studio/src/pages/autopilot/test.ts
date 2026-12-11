// Play one scene of the program page, to test it.

import { type ProgramScene, autopilot, forceScene } from "../../core/autopilot.ts";
import { basicScenes, clearActiveScene, loadBasicScenes, pressBasicScene } from "../../core/basic-scenes.ts";
import { loadScene, play, playScene } from "../../core/library.ts";
import type { Played } from "./rows.ts";
import { devices } from "../../core/api.ts";
import { failedToasts } from "../../components/toast/toast.ts";
import { notifyPlayer } from "../../shell/player.ts";

async function playStage(scene: ProgramScene & { kind: "stage" }): Promise<void> {
  clearActiveScene();
  if (scene.track === undefined) {
    await loadScene(null, scene.scene);
    notifyPlayer(await play());
  } else notifyPlayer(await playScene(scene.track, scene.scene));
}

/**
 * While `program` runs, the program shows the scene for its length and keeps running: the page never stops it. Else
 * the scene plays as from Pads.
 */
export async function testScene(played: Played, program: string | null): Promise<void> {
  const { scene } = played;
  const state = await autopilot();
  const running = state.status.state === "running" || state.status.state === "suspended";
  if (running && program !== null && state.status.program === program) {
    await forceScene(scene, played.duration_s);
    return;
  }
  if (scene.kind === "stage") {
    await playStage(scene);
    return;
  }
  const list = basicScenes().length > 0 ? basicScenes() : await loadBasicScenes();
  const basic = list.find((item) => item.id === scene.scene);
  if (basic === undefined) return;
  const { player, failed } = await pressBasicScene(basic);
  notifyPlayer(player);
  if (failed.length === 0) return;
  const lights = await devices().catch(() => []);
  failedToasts(failed, (id) => lights.find((light) => light.id === id)?.name ?? id);
}
