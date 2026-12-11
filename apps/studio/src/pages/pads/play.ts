import { activeScene, basicScenes, clearActiveScene, pressBasicScene } from "../../core/basic-scenes.ts";
import { type Player, loadScene, pause, play, playTrack, readState, running, stop } from "../../core/library.ts";
import { notifyPlayer, playerState } from "../../shell/player.ts";
import { type Catalog, itemOf, lightName } from "./items.ts";
import type { Grid, Pad, PadAction } from "../../core/pads.ts";
import { cellOf } from "./keys.ts";
import { apply } from "../../core/control.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { lightFault } from "../../components/fault/fault.ts";
import { pressTrack } from "../library/active.ts";

const holdsStage = (player: Player, pad: Pad): boolean =>
  player.state !== "empty" && player.scene === pad.scene && (player.track ?? null) === (pad.track ?? null);

/** The player holds the track of `pad` alone, or under a scene with no track, and no basic scene claims it. */
function holdsTrack(player: Player, pad: Pad): boolean {
  const claimed = basicScenes().find((scene) => scene.id === activeScene())?.track === pad.track;
  const alone = player.track === pad.track && player.scene === null;
  return player.state !== "empty" && (alone || player.under === pad.track) && !claimed;
}

const silent = (player: Player): boolean => player.state !== "empty" && player.scene !== null && player.track === null;

/** Play the track of `pad`. Under a scene with no track, the track joins the scene. A second press pauses, or resumes. */
async function pressTrackPad(pad: Pad): Promise<Player> {
  const now = await readState();
  const track = pad.track ?? "";
  if (!silent(now) || activeScene() !== null) return pressTrack(track);
  if (now.under === track && now.state !== "stopped") return now.state === "playing" ? pause() : play();
  return playTrack(track, false, true);
}

/** `active` when the pad is what plays. `playing` or `paused` when the player holds its audio. */
export function padState(pad: Pad): { active: boolean; playing: boolean; paused: boolean } {
  if (pad.kind === "action") return { active: false, playing: false, paused: false };
  const player = playerState();
  const scene = basicScenes().find((item) => item.id === pad.scene);
  let active = false;
  let held = false;
  if (pad.kind === "basic") {
    active = activeScene() === pad.scene;
    held = active && player !== null && scene?.track !== undefined && player.track === scene.track && player.scene === null;
  } else if (player !== null && player.state !== "stopped") {
    // A stopped player still holds its scene or its track, but plays nothing: the pad is not active.
    active = pad.kind === "stage" ? activeScene() === null && holdsStage(player, pad) : holdsTrack(player, pad);
    held = active;
  }
  return { active, playing: held && player?.state === "playing", paused: held && player?.state === "paused" };
}

async function pressStage(pad: Pad): Promise<void> {
  const now = await readState();
  if (activeScene() === null && holdsStage(now, pad) && now.state !== "stopped") {
    notifyPlayer(now.state === "playing" ? await pause() : await play());
    return;
  }
  clearActiveScene();
  // A scene with no track goes over a track that plays alone.
  await loadScene(pad.track ?? null, pad.scene ?? "", true);
  notifyPlayer(await play());
}

/** As on Home: On and Off reach the lights that answered when the page loaded. */
async function switchAll(catalog: Catalog, on: boolean): Promise<void> {
  const ids = await catalog.reached;
  if (ids.length > 0) await apply(ids, { power: on }, false);
}

async function runAction(action: PadAction, catalog: Catalog): Promise<void> {
  if (action === "on" || action === "off") {
    await switchAll(catalog, action === "on");
    return;
  }
  const now = await readState();
  if (action === "pause" && now.state === "playing") notifyPlayer(await pause());
  else if (action === "pause" && now.state === "paused") notifyPlayer(await play());
  if (action === "stop" && running(now)) notifyPlayer(await stop());
}

export async function pressPad(pad: Pad, catalog: Catalog, name: string): Promise<void> {
  try {
    if (pad.kind === "action") {
      if (pad.action !== undefined) await runAction(pad.action, catalog);
    } else if (pad.kind === "track") {
      notifyPlayer(await pressTrackPad(pad));
    } else if (pad.kind === "stage") {
      await pressStage(pad);
    } else {
      const scene = catalog.basic.find((item) => item.id === pad.scene);
      if (scene === undefined) return;
      const { player, failed } = await pressBasicScene(scene);
      notifyPlayer(player);
      for (const outcome of failed) faultToast(lightFault(outcome.error), lightName(catalog, outcome.id));
    }
  } catch (failure) {
    faultToast(failure, name);
  }
}

/** The key of a pad presses it, with a short squeeze of its cell in `board`. Answers `false` for a key with no pad. */
export function pressKey(event: KeyboardEvent, grid: Grid, catalog: Catalog, board: HTMLElement): boolean {
  const at = cellOf(event.code, grid.columns, grid.rows);
  const pad: Pad | undefined = at === null ? undefined : grid.pads.find((item) => item.at === at);
  const item = pad === undefined ? null : itemOf(catalog, pad);
  if (pad === undefined || item === null) return false;
  const node = board.querySelector<HTMLElement>(`[data-at="${String(pad.at)}"]`);
  node?.animate([{ transform: "scale(.96)" }, { transform: "none" }], { duration: 160 });
  void pressPad(pad, catalog, item.name);
  return true;
}
