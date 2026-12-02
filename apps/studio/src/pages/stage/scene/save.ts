// Undo, redo and Save of a scene. A change goes to the player at once, and
// to the file only on a click on Save.

import { type Clock, reload } from "./clock.ts";
import { REDO, UNDO } from "../../../components/icon/icon.ts";
import { element, typing } from "../../../core/dom.ts";
import { button } from "../../../components/button/button.ts";
import { faultToast, toast } from "../../../components/toast/toast.ts";
import type { Editor } from "./edit.ts";
import { confirmLeave } from "../layout/save.ts";
import { guard } from "../../../core/router.ts";
import { iconButton } from "../../setup/room.ts";
import { lightsButton } from "../output.ts";
import { t } from "../../../core/i18n.ts";

/** Cmd or Ctrl and Z undoes. Shift and Z, or Y, redoes. */
function keys(editor: Editor, signal: AbortSignal): void {
  document.addEventListener("keydown", (event) => {
    if (typing(event) || !(event.metaKey || event.ctrlKey)) return;
    const key = event.key.toLowerCase();
    if (key === "z" && event.shiftKey) editor.redo();
    else if (key === "z") editor.undo();
    else if (key === "y") editor.redo();
    else return;
    event.preventDefault();
  }, { signal });
}

/** Fill `host` with the buttons of `editor`. A leave with changes that are not saved asks first. */
export function sceneTools(host: HTMLElement, editor: Editor, clock: Clock, signal: AbortSignal): void {
  const undo = iconButton(UNDO, t("stage.undo"));
  const redo = iconButton(REDO, t("stage.redo"));
  const save = button(t("stage.save"), { primary: true, small: true });
  let busy = false;
  const update = (): void => {
    save.disabled = busy || !editor.dirty;
  };
  undo.addEventListener("click", () => {
    editor.undo();
  });
  redo.addEventListener("click", () => {
    editor.redo();
  });
  save.addEventListener("click", () => {
    const before = editor.storedDuration;
    busy = true;
    update();
    editor
      .write()
      .then(() => {
        toast({ tone: "success", title: t("stage.scene.saved") });
        // The player takes a new duration at a load, from the file.
        if (editor.track === null && editor.data.duration !== before) void reload(clock, editor);
      })
      .catch((error: unknown) => {
        faultToast(error, t("stage.scene.save.failed"));
      })
      .finally(() => {
        busy = false;
        update();
      });
  });
  const off = editor.on(update);
  signal.addEventListener("abort", off);
  guard(() => (editor.dirty ? confirmLeave(t("stage.scene.leave.body")) : Promise.resolve(true)), signal);
  addEventListener("beforeunload", (event) => {
    if (editor.dirty) event.preventDefault();
  }, { signal });
  keys(editor, signal);
  update();
  const history = element("div", "stage-toolbar");
  history.append(lightsButton(signal), element("span", "stage-toolbar-sep"), undo, redo);
  host.replaceChildren(history, save);
}
