// The program that runs: what shows now, the scenes that the page can show at once, and Stop.

import { type Autopilot, type Program, type ProgramScene, forceScene, sameScene, stopProgram } from "../../core/autopilot.ts";
import { STOP } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { t } from "../../core/i18n.ts";
import type { Targets } from "../remote/targets.ts";
import { clockOf, keyOf, sceneName } from "./labels.ts";

type Shown = (next: Autopilot) => void;

/** The base scene, then each scene of the program once. */
function scenesOf(program: Program): (ProgramScene | null)[] {
  const all: (ProgramScene | null)[] = [null];
  for (const item of [...program.random, ...program.timed]) {
    if (!all.some((kept) => kept !== null && keyOf(kept) === keyOf(item.scene))) all.push(item.scene);
  }
  return all;
}

function line(state: Autopilot, program: Program, known: Targets): HTMLElement {
  const { status } = state;
  const node = element("p", "autopilot-now-line");
  const name = sceneName(status.scene, program, known);
  node.append(t("autopilot.now", { scene: name }));
  if (status.ends !== null) node.append(` ${t("autopilot.until", { time: clockOf(status.ends) })}`);
  if (status.state === "suspended") {
    const held = element("span", "autopilot-tag", t("autopilot.suspended"));
    node.append(held, help(t("autopilot.suspended.help")));
  }
  if (status.waiting.length > 0) {
    const waiting = element("span", "autopilot-waiting", t("autopilot.waiting", { count: String(status.waiting.length) }));
    node.append(waiting, help(t("autopilot.waiting.help")));
  }
  return node;
}

function chips(state: Autopilot, program: Program, known: Targets, shown: Shown): HTMLElement {
  const row = element("div", "autopilot-chips");
  row.append(element("span", "autopilot-label", t("autopilot.force")), help(t("autopilot.force.help")));
  for (const scene of scenesOf(program)) {
    const chip = element("button", "autopilot-chip", scene === null ? t("autopilot.base") : sceneName(scene, program, known));
    chip.type = "button";
    chip.setAttribute("aria-pressed", String(sameScene(scene, state.status.scene)));
    chip.addEventListener("click", () => {
      forceScene(scene).then(shown, (failure: unknown) => faultToast(failure));
    });
    row.append(chip);
  }
  return row;
}

/** `null` when no program runs. */
export function nowCard(state: Autopilot, known: Targets, shown: Shown): HTMLElement | null {
  const program = state.programs.find((item) => item.id === state.status.program);
  if (program === undefined || (state.status.state !== "running" && state.status.state !== "suspended")) return null;
  const card = element("div", "autopilot-panel autopilot-now");
  const head = element("div", "autopilot-head");
  const stop = button(t("autopilot.stop"), { small: true, before: STOP });
  stop.addEventListener("click", () => {
    stopProgram().then(shown, (failure: unknown) => faultToast(failure));
  });
  head.append(element("span", "autopilot-dot"), element("span", "autopilot-name", program.name), stop);
  card.append(head, line(state, program, known), chips(state, program, known, shown));
  return card;
}
