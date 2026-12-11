// The program that runs, on one line: what shows now, and Stop. A click opens the program.

import { type Autopilot, type Program, stopProgram } from "../../core/autopilot.ts";
import { STOP } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { t } from "../../core/i18n.ts";
import type { Targets } from "../remote/targets.ts";
import { clockOf, sceneName } from "./labels.ts";

type Shown = (next: Autopilot) => void;

function line(state: Autopilot, program: Program, known: Targets): HTMLElement {
  const { status } = state;
  const node = element("p", "autopilot-now-line");
  const name = sceneName(status.scene, program, known);
  node.append(t("autopilot.now", { scene: name }));
  if (status.ends !== null) node.append(` ${t("autopilot.until", { time: clockOf(status.ends) })}`);
  if (status.takeovers.length > 0) {
    const held = element("span", "autopilot-tag", t("autopilot.hands.count", { count: String(status.takeovers.length) }));
    node.append(held, help(t("autopilot.hands.count.help")));
  }
  if (status.waiting.length > 0) {
    const waiting = element("span", "autopilot-waiting", t("autopilot.waiting", { count: String(status.waiting.length) }));
    node.append(waiting, help(t("autopilot.waiting.help")));
  }
  return node;
}

/** `null` when no program runs. */
export function nowCard(state: Autopilot, known: Targets, shown: Shown): HTMLElement | null {
  const program = state.programs.find((item) => item.id === state.status.program);
  if (program === undefined || state.status.state !== "running") return null;
  const card = element("div", "autopilot-panel autopilot-now");
  const head = element("div", "autopilot-head");
  const stop = button(t("autopilot.stop"), { before: STOP });
  stop.addEventListener("click", () => {
    stopProgram().then(shown, (failure: unknown) => faultToast(failure));
  });
  // The link covers the card: Stop and the help badges sit above it.
  const open = element("a", "autopilot-name autopilot-now-link", program.name);
  open.href = `/autopilot/${encodeURIComponent(program.id)}`;
  head.append(element("span", "autopilot-dot"), open, line(state, program, known), stop);
  card.append(head);
  return card;
}
