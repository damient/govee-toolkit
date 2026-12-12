// The head of the page: the mode, and Start or Stop.

import { type Key, explain, t } from "../../core/i18n.ts";
import type { Mode, Status } from "../../core/dreamview.ts";
import { PLAY, STOP } from "../../components/icon/icon.ts";
import { changed, flush, model } from "./model.ts";
import { startDreamview, stopDreamview } from "../../core/dreamview-live.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { Failure } from "../../core/http.ts";
import { button } from "../../components/button/button.ts";
import { type Seg, seg } from "../../components/seg/seg.ts";

const FAULTS: Record<string, Key> = {
  permission: "dreamview.fault.permission",
  unsupported: "dreamview.fault.unsupported",
};

/** The toast of a start that the server answered with `failed`. */
export function failedToast(status: Status): void {
  const fault = status.fault;
  const key = fault === null ? undefined : FAULTS[fault.code];
  toast({
    tone: "error",
    title: t("dreamview.start.failed"),
    body: key === undefined ? explain(new Failure("refused")) : t(key),
    ...(fault === null || fault.message === "" ? {} : { failure: new Failure("refused", fault.message) }),
  });
}

const running = (status: Status | null): boolean =>
  status !== null && (status.state === "on" || status.state === "starting");

async function begin(mode: Mode): Promise<void> {
  await flush();
  const next = await startDreamview(mode);
  if (next.state === "failed") failedToast(next);
}

export interface Head {
  nodes: HTMLElement[];
  /** Show the state of DreamView on the buttons. A DreamView that runs in another mode sets the mode of the page. */
  show(status: Status | null): void;
}

/** Start or Stop, after the state that `status` gives. */
function actionButton(status: () => Status | null): HTMLButtonElement {
  const action = button(t("dreamview.start"), { primary: true, before: PLAY });
  action.addEventListener("click", () => {
    action.disabled = true;
    const on = running(status());
    const work = on ? stopDreamview().then(() => null) : begin(model().mode);
    work.then(
      () => {
        action.disabled = false;
      },
      (failure: unknown) => {
        action.disabled = false;
        faultToast(failure, t(on ? "dreamview.stop.failed" : "dreamview.start.failed"));
      },
    );
  });
  return action;
}

export function head(moved: (mode: Mode) => void): Head {
  let status: Status | null = null;
  const action = actionButton(() => status);
  let mode: Seg<Mode> | null = null;
  const show = (next: Status | null): void => {
    status = next;
    const on = running(next);
    if (on && next !== null && next.mode !== model().mode) {
      model().mode = next.mode;
      mode?.set(next.mode);
      moved(next.mode);
    }
    const fresh = button(t(on ? "dreamview.stop" : "dreamview.start"), { primary: !on, before: on ? STOP : PLAY });
    action.className = fresh.className;
    action.replaceChildren(...fresh.childNodes);
    action.disabled = next?.state === "starting";
  };
  mode = seg<Mode>({
    label: t("dreamview.mode"),
    choices: [
      { value: "music", label: t("dreamview.music") },
      { value: "screen", label: t("dreamview.screen") },
    ],
    value: model().mode,
    change: (value) => {
      model().mode = value;
      changed();
      moved(value);
      // A change of mode while DreamView runs starts it again in the new mode.
      if (running(status)) {
        begin(value).catch((failure: unknown) => {
          faultToast(failure, t("dreamview.start.failed"));
        });
      }
    },
  });
  show(null);
  return { nodes: [mode.node, action], show };
}
