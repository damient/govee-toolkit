// The actions of remote access: one row each, with its ID and its limits.

import { t } from "../../core/i18n.ts";
import { PAUSE_MAX, type Remote, type RemoteAction, deleteAction, renewAction, updateAction } from "../../core/remote.ts";
import { type Targets, isTimed, labelOf } from "./targets.ts";
import { COPY, REFRESH, TRASH } from "../../components/icon/icon.ts";
import { iconButton } from "../../components/button/button.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { element } from "../../core/dom.ts";

type Shown = (next: Remote) => void;

function run(task: Promise<Remote>, shown: Shown, done?: () => void): void {
  task.then(
    (next) => {
      done?.();
      shown(next);
    },
    (failure: unknown) => {
      faultToast(failure);
    },
  );
}

function single(action: RemoteAction, change: (next: Partial<RemoteAction>) => void): HTMLElement {
  const box = element("span", "remote-limit");
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-label", t("remote.single"));
  toggle.setAttribute("aria-checked", String(action.single));
  toggle.addEventListener("click", () => {
    change({ single: !action.single });
  });
  box.append(element("span", "muted", t("remote.single")), help(t("remote.single.help")), toggle);
  return box;
}

function pause(action: RemoteAction, change: (next: Partial<RemoteAction>) => void): HTMLElement {
  const box = element("label", "remote-limit");
  const input = element("input", "remote-pause");
  input.type = "number";
  input.min = "0";
  input.max = String(PAUSE_MAX);
  input.step = "1";
  input.value = String(action.pause);
  input.addEventListener("change", () => {
    const value = Number(input.value);
    if (!Number.isInteger(value) || value < 0 || value > PAUSE_MAX) {
      input.value = String(action.pause);
      return;
    }
    change({ pause: value });
  });
  box.append(element("span", "muted", t("remote.pause")), help(t("remote.pause.help")), input);
  return box;
}

function copyButton(id: string): HTMLButtonElement {
  const node = iconButton(COPY, t("remote.copy"));
  node.addEventListener("click", () => {
    navigator.clipboard.writeText(id).then(
      () => toast({ tone: "success", title: t("remote.copied") }),
      (failure: unknown) => faultToast(failure),
    );
  });
  return node;
}

function actionRow(action: RemoteAction, known: Targets, shown: Shown): HTMLLIElement {
  const li = element("li", "remote-action");
  const change = (next: Partial<RemoteAction>): void => {
    const { id, ...rest } = { ...action, ...next };
    run(updateAction(id, rest), shown);
  };
  const head = element("div", "remote-head");
  head.append(element("span", "grow", labelOf(action.run, known)));
  const renew = iconButton(REFRESH, t("remote.renew"));
  renew.addEventListener("click", () => {
    run(renewAction(action.id), shown, () => {
      toast({ tone: "success", title: t("remote.renew.done") });
    });
  });
  const remove = iconButton(TRASH, t("remote.delete"));
  remove.addEventListener("click", () => {
    run(deleteAction(action.id), shown);
  });
  head.append(renew, remove);
  const id = element("div", "remote-id");
  id.append(element("code", "", action.id), copyButton(action.id));
  const limits = element("div", "remote-limits");
  if (isTimed(action.run, known)) limits.append(single(action, change));
  limits.append(pause(action, change));
  li.append(head, id, limits);
  return li;
}

export function actionList(state: Remote, known: Targets, shown: Shown): HTMLElement {
  const list = element("ul", "list remote-actions");
  for (const action of state.actions) list.append(actionRow(action, known, shown));
  return list;
}
