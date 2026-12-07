// The Save button and the history keys that the layout and the scene editor share.

import { faultToast, toast } from "../../components/toast/toast.ts";
import { ask } from "../../components/modal/modal.ts";
import { button } from "../../components/button/button.ts";
import { guard } from "../../core/router.ts";
import { t } from "../../core/i18n.ts";

/** Ask before the page goes with changes that are not saved. */
export function confirmLeave(body = t("stage.leave.body")): Promise<boolean> {
  return ask({
    title: t("stage.leave.title"),
    body,
    actions: [
      { label: t("stage.leave.stay"), value: false },
      { label: t("stage.leave.go"), value: true, primary: true },
    ],
  });
}

export interface SaveSpec {
  dirty: () => boolean;
  write: () => Promise<void>;
  /** The title of the toast after a save. */
  saved: string;
  /** The title of the toast after a failure. */
  failed: string;
  /** The body of the question before a leave with changes that are not saved. */
  leave?: string;
}

export interface SaveButton {
  button: HTMLButtonElement;
  /** Call after each change. */
  update: () => void;
}

/** The Save button, also on Cmd or Ctrl and S, also from a field. A leave with changes that are not saved asks first. */
export function saveButton(spec: SaveSpec, signal: AbortSignal): SaveButton {
  const node = button(t("stage.save"), { primary: true, small: true });
  let busy = false;
  const update = (): void => {
    node.disabled = busy || !spec.dirty();
  };
  node.addEventListener("click", () => {
    busy = true;
    update();
    spec
      .write()
      .then(() => {
        toast({ tone: "success", title: spec.saved });
      })
      .catch((error: unknown) => {
        faultToast(error, spec.failed);
      })
      .finally(() => {
        busy = false;
        update();
      });
  });
  addEventListener("keydown", (event) => {
    if (!(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== "s") return;
    event.preventDefault();
    if (!node.disabled) node.click();
  }, { signal });
  guard(() => (spec.dirty() ? confirmLeave(spec.leave) : Promise.resolve(true)), signal);
  addEventListener("beforeunload", (event) => {
    if (spec.dirty()) event.preventDefault();
  }, { signal });
  update();
  return { button: node, update };
}

/** Z undoes. Shift and Z, or Y, redoes. Answers `false` for another key. The caller checks Cmd or Ctrl. */
export function historyKey(event: KeyboardEvent, undo: () => void, redo: () => void): boolean {
  const key = event.key.toLowerCase();
  if (key === "z" && event.shiftKey) redo();
  else if (key === "z") undo();
  else if (key === "y") redo();
  else return false;
  event.preventDefault();
  return true;
}
