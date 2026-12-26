import "./stage.css";
import type { Room } from "../../core/api.ts";
import type { Stage } from "../../core/stage.ts";
import { type Data, boot, stageOf } from "./data.ts";
import { faultButton } from "./scene/faults.ts";
import { go, partOfPath } from "../../core/router.ts";
import { addMenu } from "./create.ts";
import { layout } from "./layout/layout.ts";
import { readState } from "../../core/library.ts";
import { NEW_ROOM, backOfQuery, stageHref } from "../../core/stage-paths.ts";
import { element } from "../../core/dom.ts";
import { stageIndex } from "./index.ts";

export { resetStage } from "./index.ts";
import { freeName, t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";
import { trashButton } from "../../components/room-delete/room-delete.ts";

function roomOf(data: Data, id: string): Room | undefined {
  if (id !== NEW_ROOM) return data.rooms.find((item) => item.id === id);
  return { id: "", name: freeName("stage.room.name", data.rooms.map((room) => room.name)), devices: [] };
}

function showRoom(root: HTMLElement, data: Data, id: string, signal: AbortSignal): void {
  const room = roomOf(data, id);
  if (!room) {
    go("/stage", true);
    return;
  }
  const faults = faultButton("failure" in data.library ? null : data.library);
  readState(room.id === "" ? undefined : { room: room.id })
    .then((state) => {
      faults.update(state.faults);
    })
    .catch(() => null);
  const body = element("div", "stage-body");
  root.replaceChildren(body);
  const saved = (kept: Room, stage: Stage): void => {
    data.stages.set(stage.room, stage);
    if (room.id === "") go(stageHref(kept.id), true);
  };
  const others = data.rooms.filter((item) => item.id !== room.id).map((item) => item.name);
  const edited = { room, stage: stageOf(data, room.id), all: data.fixtures, others };
  const { toolbar, save, name } = layout(body, edited, signal, saved);
  const end: Node[] = room.id === "" ? [toolbar, save, faults.root] : [toolbar, trashButton(room), save, faults.root];
  const head = title({ text: room.name, back: backOfQuery(), end, edit: name });
  const field = head.querySelector<HTMLInputElement>(".title-input");
  if (field) name.sync(field);
  root.prepend(head);
}

/** The Stage page: the list of the stages and the scenes at `/stage`, and the editor of one room at `/stage/<room>`. */
export function stagePage(view: HTMLElement, signal: AbortSignal): void {
  const room = partOfPath("stage");
  const head = room === null ? title({ text: t("nav.stage"), page: "stage" }) : title({ text: "", back: backOfQuery() });
  boot(view, signal, head, (root, data) => {
    if (room !== null) {
      showRoom(root, data, room, signal);
      return;
    }
    const { group, filter, body } = stageIndex(data, signal);
    root.replaceChildren(title({ text: t("nav.stage"), page: "stage", end: [filter, group, addMenu(data.rooms)] }), body);
  });
}
