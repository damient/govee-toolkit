// The head of the page: the mode, and Start or Stop.

import { type Key, explain, t } from "../../core/i18n.ts";
import type { Mode, Status } from "../../core/dreamview.ts";
import { PLAY, STOP, icon } from "../../components/icon/icon.ts";
import { changed, flush, model } from "./model.ts";
import { current, refresh, running, startDreamview, stopDreamview } from "../../core/dreamview-live.ts";
import { BROWSER, canShare, shareScreen, stopShare } from "../../core/screen-share.ts";
import { shareHelp } from "./share-help.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { Failure } from "../../core/http.ts";
import { element } from "../../core/dom.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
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

/** The user stopped the share from the browser: Live stops, as it does when the server loses its display. */
function shareEnded(): void {
  if (!running(current())) return;
  stopDreamview().catch((failure: unknown) => {
    faultToast(failure, t("dreamview.stop.failed"));
  });
}

/** `false` when the screen of this browser does not reach the server: Live does not start. */
function shared(mode: Mode): Promise<boolean> {
  if (mode !== "screen" || model().screen.display !== BROWSER) {
    stopShare();
    return Promise.resolve(true);
  }
  if (!canShare()) return shareHelp().then(() => false);
  return shareScreen(shareEnded);
}

async function begin(mode: Mode): Promise<void> {
  await flush();
  if (!(await shared(mode))) return;
  const next = await startDreamview(mode);
  if (next.state === "failed") failedToast(next);
}

export interface Head {
  nodes: HTMLElement[];
  /** Show the state of DreamView on the buttons. A DreamView that runs in another mode sets the mode of the page. */
  show(status: Status | null): void;
  /** Take the lights of the settings: start again while DreamView runs, read the status again while it is off. */
  again(): void;
}

/** Start or Stop, after the state that `status` gives. */
function actionButton(status: () => Status | null): HTMLButtonElement {
  const action = element("button", "dreamview-action");
  action.type = "button";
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
  const named = tooltip(action, t("dreamview.start"));
  let mode: Seg<Mode> | null = null;
  const show = (next: Status | null): void => {
    status = next;
    const on = running(next);
    if (on && next !== null && next.mode !== model().mode) {
      model().mode = next.mode;
      mode?.set(next.mode);
      moved(next.mode);
    }
    const label = t(on ? "dreamview.stop" : "dreamview.start");
    action.classList.toggle("on", on);
    action.setAttribute("aria-label", label);
    named(label);
    action.replaceChildren(icon(on ? STOP : PLAY));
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
  const again = (): void => {
    const work = running(status) ? begin(model().mode) : flush().then(refresh);
    work.catch((failure: unknown) => {
      faultToast(failure, t("dreamview.start.failed"));
    });
  };
  return { nodes: [mode.node, action], show, again };
}
