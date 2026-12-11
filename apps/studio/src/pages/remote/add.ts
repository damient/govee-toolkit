// The modal that adds an action: what it runs, and the scene, the track or the level.

import { t } from "../../core/i18n.ts";
import { type NewAction, type Remote, type Run, addAction } from "../../core/remote.ts";
import { CHOICES, type Choice, KINDS, type Target, type Targets } from "./targets.ts";
import { PLUS } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { element } from "../../core/dom.ts";
import { ask } from "../../components/modal/modal.ts";

const isChoice = (value: string): value is Choice => CHOICES.some((choice) => choice === value);

/** The value of an option of a Stage scene: the track and the scene. */
const keyOf = (item: Target): string => JSON.stringify([item.track, item.id]);

function listOf(choice: Choice, known: Targets): Target[] {
  if (choice === "basic_scene") return known.basic;
  if (choice === "stage_scene") return known.stage;
  return choice === "track" ? known.tracks : [];
}

/** `room` is empty for every light. */
function runOf(choice: Choice, picked: Target | undefined, level: number, room: string): Run | null {
  const where = room === "" ? {} : { room };
  if (choice === "stop") return { kind: "stop" };
  if (choice === "pause") return { kind: "pause" };
  if (choice === "on" || choice === "off") return { kind: "power", on: choice === "on", ...where };
  if (choice === "brightness") return Number.isInteger(level) && level >= 1 && level <= 100 ? { kind: "brightness", level, ...where } : null;
  if (picked === undefined) return null;
  if (choice === "basic_scene") return { kind: "basic_scene", scene: picked.id };
  if (choice === "track") return { kind: "track", track: picked.id, repeat: false };
  return picked.track === null ? { kind: "stage_scene", scene: picked.id } : { kind: "stage_scene", track: picked.track, scene: picked.id };
}

function labelled(name: string, control: HTMLElement): HTMLLabelElement {
  const node = element("label", "remote-field");
  node.append(element("span", "remote-label", name), control);
  return node;
}

/** The fields of the modal, and the action that they give: `null` while it is not complete. */
function fields(known: Targets): { content: HTMLElement; chosen: () => Run | null } {
  const content = element("div", "remote-add");
  const kind = element("select", "");
  for (const choice of CHOICES) kind.add(new Option(t(KINDS[choice]), choice));
  const target = element("select", "");
  const level = element("input", "remote-input");
  level.type = "number";
  level.min = "1";
  level.max = "100";
  level.value = "50";
  const room = element("select", "");
  room.add(new Option(t("remote.room.all"), ""));
  for (const item of known.rooms) room.add(new Option(item.name, item.id));
  const targetField = labelled(t("remote.target"), target);
  const levelField = labelled(t("remote.level"), level);
  const roomField = labelled(t("remote.room"), room);
  const choice = (): Choice => (isChoice(kind.value) ? kind.value : "stop");
  const picked = (): Target | undefined => listOf(choice(), known).find((item) => keyOf(item) === target.value);
  const refresh = (): void => {
    const list = listOf(choice(), known);
    target.replaceChildren(...list.map((item) => new Option(item.name, keyOf(item))));
    targetField.hidden = list.length === 0;
    levelField.hidden = choice() !== "brightness";
    roomField.hidden = !["on", "off", "brightness"].includes(choice());
  };
  kind.addEventListener("change", refresh);
  content.append(labelled(t("remote.kind"), kind), targetField, levelField, roomField);
  refresh();
  return { content, chosen: () => runOf(choice(), picked(), Number(level.value), room.value) };
}

/** Opens a modal that adds an action. A new action runs one at a time, with no pause. */
export function addButton(known: Targets, shown: (next: Remote) => void): HTMLButtonElement {
  const node = button(t("remote.add"), { primary: true, before: PLUS });
  node.addEventListener("click", () => {
    const { content, chosen } = fields(known);
    ask({
      title: t("remote.add.title"),
      content,
      ready: () => chosen() !== null,
      actions: [
        { label: t("modal.cancel"), value: false },
        { label: t("remote.add"), value: true, primary: true },
      ],
    })
      .then(async (yes) => {
        const run = chosen();
        if (!yes || run === null) return;
        const single = run.kind !== "stop" && run.kind !== "pause";
        const action: NewAction = { run, single, pause: 0 };
        shown(await addAction(action));
      })
      .catch((failure: unknown) => {
        faultToast(failure);
      });
  });
  return node;
}
