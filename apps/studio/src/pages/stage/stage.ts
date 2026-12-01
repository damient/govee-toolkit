import "./stage.css";
import { type Data, boot, devicesOf, stageOf } from "./data.ts";
import { faultButton } from "./scene/faults.ts";
import { go } from "../../core/router.ts";
import { addMenu } from "./create.ts";
import { layout } from "./layout/layout.ts";
import { player } from "../../core/stage.ts";
import { roomOfPath } from "./paths.ts";
import { element } from "../../core/dom.ts";
import { stageIndex } from "./index.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";

/** The editor of the room: the objects and the place of each light. */
function showRoom(root: HTMLElement, data: Data, id: string, signal: AbortSignal): void {
  const room = data.rooms.find((item) => item.id === id);
  if (!room) {
    go("/stage", true);
    return;
  }
  const faults = faultButton("failure" in data.library ? null : data.library);
  player()
    .then((state) => {
      faults.update(state.faults);
    })
    .catch(() => null);
  const body = element("div", "stage-body");
  root.replaceChildren(body);
  const { toolbar, save } = layout(body, stageOf(data, room.id), devicesOf(room, data.fixtures), signal, (saved) => {
    data.stages.set(saved.room, saved);
  });
  root.prepend(title({ text: room.name, back: "/stage", end: [toolbar, save, faults.root] }));
}

/** The Stage page: the list of the stages and the scenes at `/stage`, and the editor of one room at `/stage/<room>`. */
export function stagePage(view: HTMLElement, signal: AbortSignal): void {
  const room = roomOfPath("stage");
  boot(view, signal, (root, data) => {
    if (room !== null) {
      showRoom(root, data, room, signal);
      return;
    }
    const { group, body } = stageIndex(data, signal);
    root.replaceChildren(title({ text: t("nav.stage"), end: [group, addMenu(data.rooms, () => { go("/stage", true); })] }), body);
  });
}
