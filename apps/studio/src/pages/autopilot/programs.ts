// The programs: one card each, with its room and its schedule. A click opens the program, Play starts it.

import { type Autopilot, type Program, runningOf, startProgram } from "../../core/autopilot.ts";
import { PLAY } from "../../components/icon/icon.ts";
import { ask } from "../../components/modal/modal.ts";
import type { Room } from "../../core/api.ts";
import type { Targets } from "../remote/targets.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { iconButton } from "../../components/button/button.ts";
import { scheduleLine } from "./labels.ts";
import { t } from "../../core/i18n.ts";

export interface Context {
  rooms: Room[];
  known: Targets;
  shown: (next: Autopilot) => void;
}

/** A start stops the program that runs in the same room: ask first. Answers `true` when nothing runs there. */
function replaces(state: Autopilot, program: Program, room: string): Promise<boolean> {
  const run = state.status.running.find((item) => item.room === program.room && item.program !== program.id);
  if (run === undefined) return Promise.resolve(true);
  const old = state.programs.find((item) => item.id === run.program)?.name ?? run.program;
  return ask({
    title: t("autopilot.replace.title", { name: old }),
    body: t("autopilot.replace.body", { room, old, name: program.name }),
    outside: true,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("autopilot.replace.go"), value: true, primary: true },
    ],
  });
}

function card(state: Autopilot, program: Program, context: Context): HTMLLIElement {
  const li = element("li", "autopilot-panel autopilot-program");
  // The link covers the card: Play sits above it.
  const open = element("a", "autopilot-open");
  open.href = `/autopilot/${encodeURIComponent(program.id)}`;
  const room = context.rooms.find((item) => item.id === program.room)?.name ?? t("autopilot.missing");
  const when = program.schedules.length === 0 ? [t("autopilot.manual")] : program.schedules.map((item) => scheduleLine(item));
  open.append(element("span", "autopilot-name", program.name), element("span", "autopilot-meta", [room, ...when].join(" · ")));
  const start = iconButton(PLAY, t("autopilot.start"), { round: true });
  start.classList.add("autopilot-play");
  start.disabled = runningOf(state.status, program.id) !== undefined;
  start.addEventListener("click", () => {
    void replaces(state, program, room).then((yes) => {
      if (yes) startProgram(program.id).then(context.shown, (failure: unknown) => faultToast(failure, program.name));
    });
  });
  li.append(open, start);
  return li;
}

export function programList(state: Autopilot, context: Context): HTMLElement {
  const list = element("ul", "autopilot-programs");
  for (const program of state.programs) list.append(card(state, program, context));
  return list;
}
