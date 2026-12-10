// The actions of remote access: one card each, with its ID and its limits.

import { type Key, t } from "../../core/i18n.ts";
import { PAUSE_MAX, type Remote, type RemoteAction, deleteAction, updateAction } from "../../core/remote.ts";
import { type Targets, isTimed, labelOf } from "./targets.ts";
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
  box.append(t("remote.single"));
  if (hint !== null) box.append(help(t(hint)));
  box.append(toggle);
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
  node.setAttribute("aria-label", `${t("remote.copy")}: ${id}`);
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
  head.append(mark, element("span", "remote-name", labelOf(action.run, known)), copyButton(action.id));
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
  head.append(remove);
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
  li.append(head, limits);
  return li;
}

export function actionList(state: Remote, known: Targets, shown: Shown): HTMLElement {
  const list = element("ul", "remote-actions");
  for (const action of state.actions) list.append(actionRow(action, known, shown));
  return list;
}
