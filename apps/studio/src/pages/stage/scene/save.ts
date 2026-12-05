// Undo, redo and Save of a scene. A change goes to the player at once, and
// to the file only on a click on Save.

import { type Clock, reload } from "./clock.ts";
import { MAGNET, REDO, UNDO } from "../../../components/icon/icon.ts";
import { magnet, onMagnet, setMagnet } from "./snap.ts";
import { sceneShortcuts, shortcutsButton } from "../shortcuts.ts";
import { element, typing } from "../../../core/dom.ts";
import { button } from "../../../components/button/button.ts";
import { faultToast, toast } from "../../../components/toast/toast.ts";
import type { Editor } from "./edit.ts";
import { confirmLeave } from "../layout/save.ts";
import { guard } from "../../../core/router.ts";
import { iconButton } from "../../setup/room.ts";
import { lightsButton } from "../output.ts";
import { t } from "../../../core/i18n.ts";

/** Cmd or Ctrl and Z undoes. Shift and Z, or Y, redoes. S saves, also from a field. */
function keys(editor: Editor, save: HTMLButtonElement, signal: AbortSignal): void {
  document.addEventListener("keydown", (event) => {
    if (!(event.metaKey || event.ctrlKey)) return;
    const key = event.key.toLowerCase();
    if (key === "s") {
      event.preventDefault();
      if (!save.disabled) save.click();
      return;
    }
    if (typing(event)) return;
    if (key === "z" && event.shiftKey) editor.redo();
    else if (key === "z") editor.undo();
    else if (key === "y") editor.redo();
    else return;
    event.preventDefault();
  }, { signal });
}

function magnetButton(signal: AbortSignal): HTMLButtonElement {
  const toggle = iconButton(MAGNET, t("stage.magnet"));
  const show = (): void => {
    toggle.setAttribute("aria-pressed", String(magnet.on));
  };
  toggle.addEventListener("click", () => {
    setMagnet(!magnet.on);
  });
  onMagnet(show, signal);
  show();
  return toggle;
}

const sep = (): HTMLElement => element("span", "stage-toolbar-sep");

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
  keys(editor, save, signal);
  update();
  const history = element("div", "stage-toolbar");
  history.append(lightsButton(signal), sep(), magnetButton(signal), sep(), undo, redo, sep(), shortcutsButton(sceneShortcuts, signal));
  host.replaceChildren(history, save);
}
