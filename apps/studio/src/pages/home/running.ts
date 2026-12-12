// The alerts of Home while Autopilot programs run: one per program, with a link to Autopilot and Stop.

import { IDLE, type Program, type Status, autopilot, stopProgram } from "../../core/autopilot.ts";
import { STOP } from "../../components/icon/icon.ts";
import { alert } from "../../components/alert/alert.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { listen } from "../../core/events.ts";
import { pathOf } from "../../core/router.ts";
import { t } from "../../core/i18n.ts";

function programAlert(program: Program, shown: (next: Status) => void): HTMLElement {
  const open = element("a", "button", t("home.running.open"));
  open.href = pathOf("autopilot");
  const stop = button(t("autopilot.stop"), { before: STOP });
  stop.addEventListener("click", () => {
    stop.disabled = true;
    stopProgram(program.id).then(
      (next) => {
        shown(next.status);
      },
      (failure: unknown) => {
        stop.disabled = false;
        faultToast(failure, program.name);
      },
    );
  });
  return alert({ tone: "info", title: t("home.running", { name: program.name }), actions: [open, stop] });
}

/** Empty and hidden while no program runs. */
export function runningAlert(signal: AbortSignal): HTMLElement {
  const holder = element("div", "home-running");
  holder.hidden = true;
  let programs: Program[] = [];
  const show = (status: Status): void => {
    const runs = status.state === "running" ? status.running : [];
    const shown = runs.flatMap((run) => programs.filter((item) => item.id === run.program));
    holder.hidden = shown.length === 0;
    holder.replaceChildren(...shown.map((program) => programAlert(program, show)));
  };
  const load = (): void => {
    autopilot().then(
      (next) => {
        programs = next.programs;
        if (!signal.aborted) show(next.status);
      },
      // Home works without Autopilot: a failed read shows no alert.
      () => {
        show(IDLE);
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
