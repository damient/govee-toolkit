import { activeScene, basicScenes, clearActiveScene, pressBasicScene } from "../../core/basic-scenes.ts";
import { type Mark, NO_MARK, basicMark, stageMark, trackMark } from "../../core/marks.ts";
import { type Player, type Target, loadScene, pause, play, playTrack, readState, running, stop, targetOf } from "../../core/library.ts";
import { notifyPlayer, playerState } from "../../shell/player.ts";
import { type Catalog, itemOf, lightName } from "./items.ts";
import { reachableIds } from "../../core/api.ts";
import type { Grid, Pad, PadAction } from "../../core/pads.ts";
import { cellOf } from "./keys.ts";
import { apply } from "../../core/control.ts";
import { failedToasts, faultToast } from "../../components/toast/toast.ts";
import { pressTrack } from "../library/active.ts";

const stageOf = (player: Player | null, pad: Pad): Mark => stageMark(player, pad.track ?? null, pad.scene ?? "");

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
export function padState(pad: Pad): Mark {
  const player = playerState();
  if (pad.kind === "basic") {
    const scene = basicScenes().find((item) => item.id === pad.scene);
    return scene === undefined ? NO_MARK : basicMark(scene, player);
  }
  if (pad.kind === "stage") return stageOf(player, pad);
  return pad.kind === "track" ? trackMark(player, pad.track ?? "") : NO_MARK;
}

/** The player of the room of the Stage scene of `pad`. */
function stageTarget(pad: Pad, catalog: Catalog): Target {
  const shelf = catalog.library;
  const scenes = pad.track === undefined ? shelf.scenes : (shelf.tracks.find((track) => track.id === pad.track)?.scenes ?? []);
  const room = scenes.find((scene) => scene.id === pad.scene)?.room;
  return room === undefined ? undefined : { room };
}

async function pressStage(pad: Pad, catalog: Catalog): Promise<void> {
  const target = stageTarget(pad, catalog);
  const now = await readState(target);
  if (stageOf(now, pad).active) {
    notifyPlayer(now.state === "playing" ? await pause(target) : await play(target));
    return;
  }
  clearActiveScene();
  // A scene with no track goes over a track that plays alone. This differs on purpose from `pressStageScene`, which
  // Home and the tray panel use.
  notifyPlayer(await play(targetOf(await loadScene(pad.track ?? null, pad.scene ?? "", true))));
}

async function switchAll(catalog: Catalog, on: boolean): Promise<void> {
  const ids = await reachableIds(catalog.lights.map((light) => light.id));
  if (ids.length > 0) failedToasts(await apply(ids, { power: on }, false), (id) => lightName(catalog, id));
}

async function runAction(action: PadAction, catalog: Catalog): Promise<void> {
  if (action === "on" || action === "off") {
    await switchAll(catalog, action === "on");
    return;
  }
  // The pause and the stop act on the player that the bar shows.
  const shown = playerState();
  const target = shown === null ? undefined : targetOf(shown);
  const now = await readState(target);
  if (action === "pause" && now.state === "playing") notifyPlayer(await pause(target));
  else if (action === "pause" && now.state === "paused") notifyPlayer(await play(target));
  if (action === "stop" && running(now)) notifyPlayer(await stop(target));
}

/** The cells that wait for their press. As a card of the Library, a pad waits: a second press would pause what the first one loads. */
const pressing = new Set<number>();

export async function pressPad(pad: Pad, catalog: Catalog, name: string): Promise<void> {
  if (pressing.has(pad.at)) return;
  pressing.add(pad.at);
  try {
    if (pad.kind === "action") {
      if (pad.action !== undefined) await runAction(pad.action, catalog);
    } else if (pad.kind === "track") {
      notifyPlayer(await pressTrackPad(pad));
    } else if (pad.kind === "stage") {
      await pressStage(pad, catalog);
    } else {
      const scene = catalog.basic.find((item) => item.id === pad.scene);
      if (scene === undefined) return;
      const { player, failed } = await pressBasicScene(scene, false);
      notifyPlayer(player);
      failedToasts(failed, (id) => lightName(catalog, id));
    }
  } catch (failure) {
    faultToast(failure, name);
  } finally {
    pressing.delete(pad.at);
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
