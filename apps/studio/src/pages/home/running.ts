// The alert of Home while an Autopilot program runs, with a link to Autopilot and Stop.

import { type Program, type Status, autopilot, stopProgram } from "../../core/autopilot.ts";
import { STOP } from "../../components/icon/icon.ts";
import { alert } from "../../components/alert/alert.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { listen } from "../../core/events.ts";
import { pathOf } from "../../core/router.ts";
import { t } from "../../core/i18n.ts";

/** Empty and hidden while no program runs. */
export function runningAlert(signal: AbortSignal): HTMLElement {
  const holder = element("div", "home-running");
  holder.hidden = true;
  let programs: Program[] = [];
  const show = (status: Status): void => {
    const program = programs.find((item) => item.id === status.program);
    const runs = status.state === "running" || status.state === "suspended";
    holder.hidden = program === undefined || !runs;
    if (program === undefined || !runs) {
      holder.replaceChildren();
      return;
    }
    const open = element("a", "button", t("home.running.open"));
    open.href = pathOf("autopilot");
    const stop = button(t("autopilot.stop"), { before: STOP });
    stop.addEventListener("click", () => {
      stop.disabled = true;
      stopProgram().then(
        (next) => {
          show(next.status);
        },
        (failure: unknown) => {
          stop.disabled = false;
          faultToast(failure, program.name);
        },
      );
    });
    holder.replaceChildren(alert({ tone: "info", title: t("home.running", { name: program.name }), actions: [open, stop] }));
  };
  const load = (): void => {
    autopilot().then(
      (next) => {
        programs = next.programs;
        if (!signal.aborted) show(next.status);
      },
      // Home works without Autopilot: a failed read shows no alert.
      () => {
        show({ state: "idle", program: null, scene: null, ends: null, forced: false, waiting: [] });
      },
    );
  };
  const stop = listen((event) => {
    if (event.kind === "autopilot") show(event.status);
    else if (event.kind === "changed" && (event.what === "autopilot" || event.what === "all")) load();
  });
  signal.addEventListener("abort", stop);
  load();
  return holder;
}
