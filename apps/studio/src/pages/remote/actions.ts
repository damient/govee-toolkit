// The actions of remote access: one card each, with its ID and its limits.

import { type Key, t } from "../../core/i18n.ts";
import { PAUSE_MAX, type Remote, type RemoteAction, deleteAction, updateAction } from "../../core/remote.ts";
import { type Target, type Targets, isTimed, labelOf } from "./targets.ts";
import {
  BULB,
  BULB_OFF,
  COPY,
  MUSIC,
  PAUSE,
  SPARKLES,
  STAGE,
  STOP,
  SUN,
  TRASH,
  icon,
} from "../../components/icon/icon.ts";
import type { Run } from "../../core/remote.ts";
import { iconButton } from "../../components/button/button.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { element } from "../../core/dom.ts";
import { ask } from "../../components/modal/modal.ts";

type Shown = (next: Remote) => void;

function run(task: Promise<Remote>, shown: Shown): void {
  task.then(
    (next) => {
      shown(next);
    },
    (failure: unknown) => {
      faultToast(failure);
    },
  );
}

/** The switch of one run at a time. `set` gets the new value. Shared by an action and by all the actions. */
export function singleLimit(on: boolean, hint: Key | null, set: (on: boolean) => void): HTMLElement {
  const box = element("span", "remote-limit");
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-label", t("remote.single"));
  toggle.setAttribute("aria-checked", String(on));
  toggle.addEventListener("click", () => {
    set(!on);
  });
  box.append(toggle, t("remote.single"));
  if (hint !== null) box.append(help(t(hint)));
  return box;
}

/** The pause in minutes. `set` gets a valid value only. */
export function pauseLimit(minutes: number, hint: Key, set: (minutes: number) => void): HTMLElement {
  const box = element("label", "remote-limit");
  const input = element("input", "remote-input");
  input.type = "number";
  input.min = "0";
  input.max = String(PAUSE_MAX);
  input.step = "1";
  input.value = String(minutes);
  input.addEventListener("change", () => {
    const value = Number(input.value);
    if (!Number.isInteger(value) || value < 0 || value > PAUSE_MAX) {
      input.value = String(minutes);
      return;
    }
    set(value);
  });
  box.append(t("remote.pause"), help(t(hint)), input);
  return box;
}

/** The room of an action. A track with no room plays on the default output, the other kinds reach every room. */
function roomLimit(target: Run, rooms: Target[], set: (room: string | undefined) => void): HTMLElement | null {
  if (target.kind === "basic_scene" || target.kind === "stage_scene") return null;
  if (rooms.length === 0 && target.room === undefined) return null;
  const box = element("label", "remote-limit");
  const select = element("select", "remote-input");
  select.add(new Option(t(target.kind === "track" ? "stage.room.audio.default" : "remote.room.all"), ""));
  for (const item of rooms) select.add(new Option(item.name, item.id));
  // A room that is gone keeps its line: the run fails with `missing` until a change.
  if (target.room !== undefined && !rooms.some((item) => item.id === target.room)) select.add(new Option(t("remote.missing"), target.room));
  select.value = target.room ?? "";
  select.addEventListener("change", () => {
    set(select.value === "" ? undefined : select.value);
  });
  box.append(t("remote.room"), select);
  return box;
}

/** `target` on `room`, or on every room for `undefined`. */
function placed(target: Run, room: string | undefined): Run {
  const where = room === undefined ? {} : { room };
  switch (target.kind) {
    case "basic_scene":
    case "stage_scene":
      return target;
    case "track":
      return { kind: "track", track: target.track, repeat: target.repeat, ...where };
    case "power":
      return { kind: "power", on: target.on, ...where };
    case "brightness":
      return { kind: "brightness", level: target.level, ...where };
    case "stop":
    case "pause":
      return { kind: target.kind, ...where };
    default:
      return target;
  }
}

const ICONS: Record<Run["kind"], string> = {
  basic_scene: SPARKLES,
  stage_scene: STAGE,
  track: MUSIC,
  stop: STOP,
  pause: PAUSE,
  power: BULB,
  brightness: SUN,
};

function iconOf(target: Run): string {
  return target.kind === "power" && !target.on ? BULB_OFF : ICONS[target.kind];
}

/** Shows the last part of the UUID, and copies all of it. */
function copyButton(id: string): HTMLButtonElement {
  const node = element("button", "remote-badge");
  node.type = "button";
  node.title = t("remote.copy");
  node.setAttribute("aria-label", t("remote.named", { kind: t("remote.copy"), name: id }));
  node.append(element("code", "", id.split("-").at(-1) ?? id), icon(COPY));
  node.addEventListener("click", () => {
    navigator.clipboard.writeText(id).then(
      () => toast({ tone: "success", title: t("remote.copied") }),
      (failure: unknown) => faultToast(failure),
    );
  });
  return node;
}

function confirmDelete(): Promise<boolean> {
  return ask({
    icon: TRASH,
    title: t("remote.delete.title"),
    body: t("remote.delete.body"),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("remote.delete"), value: true, primary: true },
    ],
  });
}

function actionRow(action: RemoteAction, known: Targets, shown: Shown): HTMLLIElement {
  const li = element("li", "remote-panel remote-action");
  const change = (next: Partial<RemoteAction>): void => {
    const { id, ...rest } = { ...action, ...next };
    run(updateAction(id, rest), shown);
  };
  const head = element("div", "remote-head");
  const mark = element("span", "remote-icon");
  mark.append(icon(iconOf(action.run)));
  const tools = element("span", "remote-tools");
  tools.append(copyButton(action.id));
  head.append(mark, element("span", "remote-name", labelOf(action.run, known)), tools);
  const remove = iconButton(TRASH, t("remote.delete"));
  remove.addEventListener("click", () => {
    confirmDelete().then(
      (yes) => {
        if (yes) run(deleteAction(action.id), shown);
      },
      (failure: unknown) => {
        faultToast(failure);
      },
    );
  });
  tools.append(remove);
  const limits = element("div", "remote-limits");
  const player = action.run.kind === "stop" || action.run.kind === "pause";
  if (player || isTimed(action.run, known)) {
    limits.append(
      singleLimit(action.single, player ? null : "remote.single.help", (single) => {
        change({ single });
      }),
    );
  }
  limits.append(
    pauseLimit(action.pause, "remote.pause.help", (pause) => {
      change({ pause });
    }),
  );
  const room = roomLimit(action.run, known.rooms, (next) => {
    change({ run: placed(action.run, next) });
  });
  if (room !== null) limits.append(room);
  li.append(head, limits);
  return li;
}

export function actionList(state: Remote, known: Targets, shown: Shown): HTMLElement {
  const list = element("ul", "remote-actions");
  for (const action of state.actions) list.append(actionRow(action, known, shown));
  return list;
}
