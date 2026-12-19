// The lens of each camera for one scene. The aim of a camera stays the one of the room: a drag in the view does not reach the scene.

import type { Block, Lens } from "../../../core/stage.ts";
import { FOV, onLens } from "../layout/lens.ts";
import { redraw, state } from "../layout/model.ts";
import type { Editor } from "./edit.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { isCamera } from "../layout/camera.ts";
import { t } from "../../../core/i18n.ts";

/** The focal field changes the lens at each key: the write waits for a pause. */
const PAUSE_MS = 400;

function setLens(o: Block, lens: Partial<Lens>): void {
  if (lens.fov === undefined) delete o.fov;
  else o.fov = lens.fov;
  if (lens.portrait) o.portrait = true;
  else delete o.portrait;
}

const lensOf = (o: Block): Lens => ({ fov: o.fov ?? FOV, ...(o.portrait ? { portrait: true as const } : {}) });

/** Give the cameras of the room the lenses of the scene. A change of lens goes into the file at once, apart from Save and Undo. */
export function sceneLenses(editor: Editor, signal: AbortSignal): void {
  for (const o of state.objects.filter(isCamera)) {
    const lens = editor.data.lenses?.[o.id];
    if (lens) setLens(o, lens);
  }
  redraw();
  let timer = 0;
  const write = (): void => {
    timer = 0;
    editor.writeLenses(editor.data.lenses ?? {}).catch((error: unknown) => {
      faultToast(error, t("stage.scene.save.failed"));
    });
  };
  onLens((o) => {
    editor.data.lenses = { ...editor.data.lenses, [o.id]: lensOf(o) };
    clearTimeout(timer);
    timer = window.setTimeout(write, PAUSE_MS);
  }, signal);
  signal.addEventListener("abort", () => {
    if (timer === 0) return;
    clearTimeout(timer);
    write();
  });
}
