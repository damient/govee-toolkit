// The programs: one card each, with its room, its schedule, Start, Edit and Delete.

import { type Autopilot, type Program, deleteProgram, startProgram } from "../../core/autopilot.ts";
import { EDIT, PLAY, TRASH } from "../../components/icon/icon.ts";
import { button, iconButton } from "../../components/button/button.ts";
import type { Room } from "../../core/api.ts";
import type { Targets } from "../remote/targets.ts";
import { ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { go } from "../../core/router.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { scheduleLine } from "./labels.ts";
import { t } from "../../core/i18n.ts";

export interface Context {
  rooms: Room[];
  known: Targets;
  shown: (next: Autopilot) => void;
  /** Reads the page again, after an edit. */
  reload: () => void;
}

function confirmDelete(program: Program): Promise<boolean> {
  return ask({
    icon: TRASH,
    title: t("autopilot.delete.title", { name: program.name }),
    body: t("autopilot.delete.body"),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("autopilot.delete"), value: true, primary: true },
    ],
  });
}

function remove(program: Program, context: Context): void {
  confirmDelete(program)
    .then(async (yes) => {
      if (!yes) return;
      await deleteProgram(program.id);
      context.reload();
    })
    .catch((failure: unknown) => faultToast(failure, program.name));
}

function card(state: Autopilot, program: Program, context: Context): HTMLLIElement {
  const li = element("li", "autopilot-panel autopilot-program");
  const head = element("div", "autopilot-head");
  const running = state.status.program === program.id;
  const start = button(t("autopilot.start"), { small: true, primary: true, before: PLAY });
  start.disabled = !state.enabled || running;
  start.addEventListener("click", () => {
    startProgram(program.id).then(context.shown, (failure: unknown) => faultToast(failure, program.name));
  });
  const change = iconButton(EDIT, t("autopilot.edit"));
  change.addEventListener("click", () => {
    go(`/autopilot/${encodeURIComponent(program.id)}`);
  });
  const drop = iconButton(TRASH, t("autopilot.delete"));
  drop.addEventListener("click", () => {
    remove(program, context);
  });
  head.append(element("span", "autopilot-name", program.name), start, change, drop);
  const room = context.rooms.find((item) => item.id === program.room)?.name ?? t("autopilot.missing");
  const when = program.schedules.length === 0 ? [t("autopilot.manual")] : program.schedules.map((item) => scheduleLine(item));
  li.append(head, element("p", "autopilot-meta", [room, ...when].join(" · ")));
  return li;
}

export function programList(state: Autopilot, context: Context): HTMLElement {
  const list = element("ul", "autopilot-programs");
  for (const program of state.programs) list.append(card(state, program, context));
  return list;
}
