import "./stage.css";
import { type Data, boot, devicesOf, stageOf } from "./data.ts";
import { type Pick, liveHref, pickOfQuery, roomOfPath } from "./paths.ts";
import type { Library } from "../../core/stage.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { faultButton } from "./scene/faults.ts";
import { go } from "../../core/router.ts";
import { sceneMode } from "./scene/scene.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";

/** The last scene of each room, while Studio stays open. */
const picks = new Map<string, Pick>();

/** The name of the scene of `pick`, or `null` when the library holds no such scene of `room`. */
function sceneName(library: Library, pick: Pick, room: string): string | null {
  const scenes = pick.track === null ? library.scenes : library.tracks.find((track) => track.id === pick.track)?.scenes;
  const scene = scenes?.find((s) => s.id === pick.scene);
  return scene?.room === room ? scene.name : null;
}

/** Write the open scene in the address, while the page shows `room`. */
function address(room: string, pick: Pick): void {
  const path = liveHref(room, pick);
  if (roomOfPath("stage-live") === room && location.pathname + location.search !== path) history.replaceState(null, "", path);
}

function showRoom(root: HTMLElement, data: Data, id: string, signal: AbortSignal): void {
  const room = data.rooms.find((item) => item.id === id);
  if (!room) {
    go("/stage", true);
    return;
  }
  const fromQuery = pickOfQuery();
  if (fromQuery) picks.set(room.id, fromQuery);
  const body = element("div", "stage-body");
  if ("failure" in data.library) {
    root.replaceChildren(title({ text: room.name, back: "/stage" }), body);
    body.append(alert({ tone: "error", title: t("stage.library.failed"), failure: data.library.failure }));
    return;
  }
  const pick = picks.get(room.id);
  const name = pick ? sceneName(data.library, pick, room.id) : null;
  if (!pick || name === null) {
    picks.delete(room.id);
    go("/stage", true);
    return;
  }
  const faults = faultButton(data.library);
  const tools = element("div", "stage-tools");
  root.replaceChildren(title({ text: `${name} - ${room.name}`, back: "/stage", end: [tools, faults.root] }), body);
  address(room.id, pick);
  const ctx = { stage: stageOf(data, room.id), devices: devicesOf(room, data.fixtures), library: data.library };
  sceneMode(body, { ...ctx, pick, faults: faults.update, tools }, signal);
}

/** The live editor of one scene of a room, at `/stage-live/<room>`. A query with `track` and `scene` names the scene. With none, the page opens the last scene of the room, or goes back to Stage. */
export function stageLivePage(view: HTMLElement, signal: AbortSignal): void {
  const room = roomOfPath("stage-live");
  if (room === null) {
    go("/stage", true);
    return;
  }
  boot(view, signal, (root, data) => {
    showRoom(root, data, room, signal);
  });
}
