import "./stage.css";
import { type Data, boot, devicesOf, options, stageOf } from "./data.ts";
import { liveHref, pickOfQuery, roomOfPath } from "./paths.ts";
import type { Pick } from "./scene/picker.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { faultButton } from "./scene/faults.ts";
import { go } from "../../core/router.ts";
import { sceneMode } from "./scene/scene.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";

/** The last scene of each room, while Studio stays open. */
const picks = new Map<string, Pick>();

/** Write the open scene in the address, while the page shows `room`. */
function address(room: string, pick: Pick | null): void {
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
  const faults = faultButton("failure" in data.library ? null : data.library);
  const picker = element("div", "stage-picker");
  const body = element("div", "stage-body");
  root.replaceChildren(title({ text: room.name, back: "/stage", end: [picker, faults.root, options()] }), body);
  if ("failure" in data.library) {
    body.append(alert({ tone: "error", title: t("stage.library.failed"), failure: data.library.failure }));
    return;
  }
  const opened = (pick: Pick | null): void => {
    if (pick) picks.set(room.id, pick);
    else picks.delete(room.id);
    address(room.id, pick);
  };
  const ctx = { stage: stageOf(data, room.id), devices: devicesOf(room, data.fixtures), library: data.library };
  sceneMode(body, { ...ctx, pick: picks.get(room.id) ?? null, faults: faults.update, opened, picker }, signal);
}

/** The live editor of the scenes of one room, at `/stage-live/<room>`. A query with `track` and `scene` opens that scene. */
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
