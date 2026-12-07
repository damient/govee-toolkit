// Undo, redo and Save of a scene. A change goes to the player at once, and
// to the file only on a click on Save.

import { type Clock, reload } from "./clock.ts";
import { MAGNET, REDO, UNDO } from "../../../components/icon/icon.ts";
import { magnet, onMagnet, setMagnet } from "./snap.ts";
import { sceneShortcuts, shortcutsButton } from "../shortcuts.ts";
import { element, typing } from "../../../core/dom.ts";
import type { Editor } from "./edit.ts";
import { historyKey, saveButton } from "../save.ts";
import { iconButton } from "../../../components/button/button.ts";
import { lightsButton } from "../output.ts";
import { t } from "../../../core/i18n.ts";

/** Cmd or Ctrl and Z undoes. Shift and Z, or Y, redoes. */
function keys(editor: Editor, signal: AbortSignal): void {
  document.addEventListener("keydown", (event) => {
    if (!(event.metaKey || event.ctrlKey) || typing(event)) return;
    historyKey(
      event,
      () => {
        editor.undo();
      },
      () => {
        editor.redo();
      },
    );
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
  const { button: save, update } = saveButton(
    {
      dirty: () => editor.dirty,
      write: async () => {
        const before = editor.storedDuration;
        await editor.write();
        // The player takes a new duration at a load, from the file.
        if (editor.track === null && editor.data.duration !== before) void reload(clock, editor);
      },
      saved: t("stage.scene.saved"),
      failed: t("stage.scene.save.failed"),
      leave: t("stage.scene.leave.body"),
    },
    signal,
  );
  undo.addEventListener("click", () => {
    editor.undo();
  });
  redo.addEventListener("click", () => {
    editor.redo();
  });
  const off = editor.on((change) => {
    if (change !== "move") update();
  });
  signal.addEventListener("abort", off);
  keys(editor, signal);
  const history = element("div", "stage-toolbar");
  history.append(lightsButton(signal), sep(), magnetButton(signal), sep(), undo, redo, sep(), shortcutsButton(sceneShortcuts, signal));
  host.replaceChildren(history, save);
}
