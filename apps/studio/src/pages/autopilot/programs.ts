// The programs: one card each, with its room and its schedule. A click opens the program, Play starts it.

import { type Autopilot, type Program, startProgram } from "../../core/autopilot.ts";
import { PLAY } from "../../components/icon/icon.ts";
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
  start.disabled = state.status.program === program.id;
  start.addEventListener("click", () => {
    startProgram(program.id).then(context.shown, (failure: unknown) => faultToast(failure, program.name));
  });
  li.append(open, start);
  return li;
}

export function programList(state: Autopilot, context: Context): HTMLElement {
  const list = element("ul", "autopilot-programs");
  for (const program of state.programs) list.append(card(state, program, context));
  return list;
}
