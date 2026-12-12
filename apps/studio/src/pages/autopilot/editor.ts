// The page of one program: `/autopilot/new` creates one, `/autopilot/<id>` edits it.

import { type NewProgram, type Program, type Status, addProgram, autopilot, deleteProgram, runningOf, stopProgram, updateProgram } from "../../core/autopilot.ts";
import { type Room, rooms } from "../../core/api.ts";
import { blank, programForm } from "./form.ts";
import { explain, t } from "../../core/i18n.ts";
import { go, guard } from "../../core/router.ts";
import { type Targets, targets } from "../remote/targets.ts";
import { alert } from "../../components/alert/alert.ts";
import { ask, confirmLeave } from "../../components/modal/modal.ts";
import { button, iconButton } from "../../components/button/button.ts";
import { STOP, TRASH } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { listen } from "../../core/events.ts";
import type { Played } from "./rows.ts";
import { testScene } from "./test.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { handsPanel } from "./hands.ts";
import { loading } from "../../components/loading/loading.ts";
import { title } from "../../components/title/title.ts";

const HOME = "/autopilot";

/** The ID of the program in the path, `null` for a new one. */
function idOfPath(): string | null {
  const rest = location.pathname.replace(/^\/autopilot\/?/u, "").replace(/\/+$/u, "");
  return rest === "" || rest === "new" ? null : decodeURIComponent(rest);
}

function save(id: string | null, program: NewProgram): Promise<void> {
  return id === null ? addProgram(program) : updateProgram(id, program);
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

/** Delete, in the title of a program that exists. The page then goes back to the list. */
function deleteButton(program: Program, leave: () => void): HTMLButtonElement {
  const node = iconButton(TRASH, t("autopilot.delete"), { round: true });
  node.classList.add("danger");
  node.addEventListener("click", () => {
    confirmDelete(program)
      .then(async (yes) => {
        if (!yes) return;
        await deleteProgram(program.id);
        leave();
      })
      .catch((failure: unknown) => faultToast(failure, program.name));
  });
  return node;
}

/** An alert while the program runs, with Stop. Empty and hidden otherwise. */
function playingAlert(id: string | null, status: Status, signal: AbortSignal): HTMLElement {
  const holder = element("div", "autopilot-playing");
  const show = (next: Status): void => {
    const runs = id !== null && runningOf(next, id) !== undefined;
    holder.hidden = !runs;
    if (!runs || id === null) {
      holder.replaceChildren();
      return;
    }
    const stop = button(t("autopilot.stop"), { before: STOP });
    stop.addEventListener("click", () => {
      stop.disabled = true;
      stopProgram(id).then(
        (state) => {
          show(state.status);
        },
        (failure: unknown) => {
          stop.disabled = false;
          faultToast(failure);
        },
      );
    });
    holder.replaceChildren(alert({ tone: "info", title: t("autopilot.playing"), actions: [stop] }));
  };
  show(status);
  const stop = listen((event) => {
    if (event.kind === "autopilot") show(event.status);
  });
  signal.addEventListener("abort", stop);
  return holder;
}

/** Play of a row of scenes: a fault shows in a toast. */
function playOf(id: string | null): (scene: Played) => void {
  return (scene) => {
    testScene(scene, id).catch((failure: unknown) => faultToast(failure));
  };
}

function draw(view: HTMLElement, signal: AbortSignal, start: NewProgram | Program, found: { rooms: Room[]; known: Targets; status: Status }): void {
  const id = "id" in start ? start.id : null;
  const form = programForm(start, found.rooms, found.known, playOf(id));
  const first = JSON.stringify(form.read());
  let saved = false;
  const dirty = (): boolean => !saved && JSON.stringify(form.read()) !== first;
  const cancel = button(t("modal.cancel"));
  cancel.addEventListener("click", () => {
    go(HOME);
  });
  const store = button(t("autopilot.form.save"), { primary: true });
  const update = (): void => {
    store.disabled = form.read() === null;
  };
  store.addEventListener("click", () => {
    const program = form.read();
    if (program === null) return;
    store.disabled = true;
    save(id, program).then(
      () => {
        saved = true;
        go(HOME);
      },
      (failure: unknown) => {
        update();
        faultToast(failure, program.name);
      },
    );
  });
  form.node.addEventListener("input", update);
  form.node.addEventListener("change", update);
  guard(() => (dirty() ? confirmLeave(t("autopilot.leave.body")) : Promise.resolve(true)), signal);
  addEventListener("beforeunload", (event) => {
    if (dirty()) event.preventDefault();
  }, { signal });
  update();
  const end: HTMLElement[] = [cancel, store];
  if ("id" in start) {
    end.unshift(
      deleteButton(start, () => {
        saved = true;
        go(HOME);
      }),
    );
  }
  const head = title({ text: t(id === null ? "autopilot.form.new" : "autopilot.form.edit"), back: HOME, end });
  view.replaceChildren(head, playingAlert(id, found.status, signal), handsPanel(id, found.status, found.known, signal), form.node);
}

export function programPage(view: HTMLElement, signal: AbortSignal): void {
  const id = idOfPath();
  view.append(title({ text: t(id === null ? "autopilot.form.new" : "autopilot.form.edit"), back: HOME }), loading());
  Promise.all([autopilot(), rooms(), targets()]).then(
    ([state, list, known]) => {
      if (signal.aborted) return;
      const program = id === null ? blank(list, known) : state.programs.find((item) => item.id === id);
      if (program === undefined) {
        view.replaceChildren(title({ text: t("autopilot.form.edit"), back: HOME }), alert({ tone: "error", title: t("autopilot.form.gone") }));
        return;
      }
      draw(view, signal, program, { rooms: list, known, status: state.status });
    },
    (failure: unknown) => {
      view.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
}
