// The programs that run, one line each: what shows now, and Stop. A click opens the program.

import { type Autopilot, type Program, type Running, stopProgram } from "../../core/autopilot.ts";
import { STOP } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { t } from "../../core/i18n.ts";
import type { Targets } from "../remote/targets.ts";
import { clockOf, sceneName } from "./labels.ts";

type Shown = (next: Autopilot) => void;

function tag(text: string, hint: string, kind = "autopilot-tag"): HTMLElement[] {
  return [element("span", kind, text), help(hint)];
}

function line(state: Autopilot, run: Running, program: Program, known: Targets): HTMLElement {
  const node = element("p", "autopilot-now-line");
  const holder = state.programs.find((item) => item.id === run.playerHolder);
  node.append(t("autopilot.now", { scene: sceneName(run.scene, program, known) }));
  if (run.ends !== null) node.append(` ${t("autopilot.until", { time: clockOf(run.ends) })}`);
  if (holder !== undefined) node.append(...tag(t("autopilot.shared"), t("autopilot.shared.help", { name: holder.name })));
  if (run.lent.length > 0) node.append(...tag(t(run.lent.length === 1 ? "autopilot.lent.one" : "autopilot.lent", { count: String(run.lent.length) }), t("autopilot.lent.help")));
  if (run.takeovers.length > 0) node.append(...tag(t("autopilot.hands.count", { count: String(run.takeovers.length) }), t("autopilot.hands.count.help")));
  if (run.waiting.length > 0) node.append(...tag(t(run.waiting.length === 1 ? "autopilot.waiting.one" : "autopilot.waiting", { count: String(run.waiting.length) }), t("autopilot.waiting.help"), "autopilot-waiting"));
  return node;
}

/** Stops `program`. `shown` gets the answer of the server. */
export function stopButton(program: Program, shown: Shown): HTMLButtonElement {
  const stop = button(t("autopilot.stop"), { before: STOP });
  stop.addEventListener("click", () => {
    stop.disabled = true;
    stopProgram(program.id).then(shown, (failure: unknown) => {
      stop.disabled = false;
      faultToast(failure, program.name);
    });
  });
  return stop;
}

function card(state: Autopilot, run: Running, program: Program, known: Targets, shown: Shown): HTMLElement {
  const node = element("div", "autopilot-panel autopilot-now");
  const head = element("div", "autopilot-head");
  const stop = stopButton(program, shown);
  // The link covers the card: Stop and the help badges sit above it.
  const open = element("a", "autopilot-name autopilot-now-link", program.name);
  open.href = `/autopilot/${encodeURIComponent(program.id)}`;
  head.append(element("span", "autopilot-dot"), open, line(state, run, program, known), stop);
  node.append(head);
  return node;
}

/** One card per program that runs, the oldest start first. */
export function nowCards(state: Autopilot, known: Targets, shown: Shown): HTMLElement[] {
  if (state.status.state !== "running") return [];
  return state.status.running.flatMap((run) => {
    const program = state.programs.find((item) => item.id === run.program);
    return program === undefined ? [] : [card(state, run, program, known, shown)];
  });
}
