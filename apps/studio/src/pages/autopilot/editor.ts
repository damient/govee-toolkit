// The page of one program: `/autopilot/new` creates one, `/autopilot/<id>` edits it.

import { type NewProgram, type Program, addProgram, autopilot, updateProgram } from "../../core/autopilot.ts";
import { type Room, rooms } from "../../core/api.ts";
import { blank, programForm } from "./form.ts";
import { explain, t } from "../../core/i18n.ts";
import { go, guard } from "../../core/router.ts";
import { type Targets, targets } from "../remote/targets.ts";
import { alert } from "../../components/alert/alert.ts";
import { button } from "../../components/button/button.ts";
import { confirmLeave } from "../stage/save.ts";
import { faultToast } from "../../components/toast/toast.ts";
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

function draw(view: HTMLElement, signal: AbortSignal, start: NewProgram | Program, found: { rooms: Room[]; known: Targets }): void {
  const id = "id" in start ? start.id : null;
  const form = programForm(start, found.rooms, found.known);
  const first = JSON.stringify(form.read());
  let saved = false;
  const dirty = (): boolean => !saved && JSON.stringify(form.read()) !== first;
  const cancel = button(t("modal.cancel"), { small: true });
  cancel.addEventListener("click", () => {
    go(HOME);
  });
  const store = button(t("autopilot.form.save"), { small: true, primary: true });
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
  const head = title({ text: t(id === null ? "autopilot.form.new" : "autopilot.form.edit"), back: HOME, end: [cancel, store] });
  view.replaceChildren(head, form.node);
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
      draw(view, signal, program, { rooms: list, known });
    },
    (failure: unknown) => {
      view.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
}
