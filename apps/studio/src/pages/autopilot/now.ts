// The programs that run, one line each: what shows now, and Stop. A click opens the program.

import { type Autopilot, type Program, type Running, stopProgram } from "../../core/autopilot.ts";
import type { Room } from "../../core/api.ts";
import { STOP } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { t } from "../../core/i18n.ts";
import type { Targets } from "../remote/targets.ts";
import { clockOf, sceneName } from "./labels.ts";

type Shown = (next: Autopilot) => void;

interface Found {
  rooms: Room[];
  known: Targets;
}

function tag(text: string, hint: string, kind = "autopilot-tag"): HTMLElement[] {
  return [element("span", kind, text), help(hint)];
}

/** The program that started later in a room on the same audio output, and holds the player. */
function holderOf(state: Autopilot, run: Running, rooms: Room[]): Program | undefined {
  if (run.player) return undefined;
  const audio = (room: string): string => rooms.find((item) => item.id === room)?.audio ?? "";
  const later = state.status.running.slice(state.status.running.indexOf(run) + 1);
  const holder = later.find((item) => item.player && item.room !== run.room && audio(item.room) === audio(run.room));
  return holder === undefined ? undefined : state.programs.find((item) => item.id === holder.program);
}

function line(state: Autopilot, run: Running, program: Program, found: Found): HTMLElement {
  const node = element("p", "autopilot-now-line");
  const holder = holderOf(state, run, found.rooms);
  // A program with no player shows its base scene in place of a Stage scene.
  const scene = holder !== undefined && run.scene?.kind === "stage" ? null : run.scene;
  node.append(t("autopilot.now", { scene: sceneName(scene, program, found.known) }));
  if (run.ends !== null) node.append(` ${t("autopilot.until", { time: clockOf(run.ends) })}`);
  if (holder !== undefined) node.append(...tag(t("autopilot.shared"), t("autopilot.shared.help", { name: holder.name })));
  if (run.lent.length > 0) node.append(...tag(t(run.lent.length === 1 ? "autopilot.lent.one" : "autopilot.lent", { count: String(run.lent.length) }), t("autopilot.lent.help")));
  if (run.takeovers.length > 0) node.append(...tag(t("autopilot.hands.count", { count: String(run.takeovers.length) }), t("autopilot.hands.count.help")));
  if (run.waiting.length > 0) node.append(...tag(t(run.waiting.length === 1 ? "autopilot.waiting.one" : "autopilot.waiting", { count: String(run.waiting.length) }), t("autopilot.waiting.help"), "autopilot-waiting"));
  return node;
}

function card(state: Autopilot, run: Running, program: Program, found: Found, shown: Shown): HTMLElement {
  const node = element("div", "autopilot-panel autopilot-now");
  const head = element("div", "autopilot-head");
  const stop = button(t("autopilot.stop"), { before: STOP });
  stop.addEventListener("click", () => {
    stop.disabled = true;
    stopProgram(program.id).then(shown, (failure: unknown) => {
      stop.disabled = false;
      faultToast(failure, program.name);
    });
  });
  // The link covers the card: Stop and the help badges sit above it.
  const open = element("a", "autopilot-name autopilot-now-link", program.name);
  open.href = `/autopilot/${encodeURIComponent(program.id)}`;
  head.append(element("span", "autopilot-dot"), open, line(state, run, program, found), stop);
  node.append(head);
  return node;
}

/** One card per program that runs, the oldest start first. */
export function nowCards(state: Autopilot, found: Found, shown: Shown): HTMLElement[] {
  if (state.status.state !== "running") return [];
  return state.status.running.flatMap((run) => {
    const program = state.programs.find((item) => item.id === run.program);
    return program === undefined ? [] : [card(state, run, program, found, shown)];
  });
}
