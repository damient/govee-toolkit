// The live editor: the lit view, the inspector and the timeline of one scene of the room.

import { Clock, prepare, stopOnLeave, toggle } from "./clock.ts";
import { type Fixture, type Library, type PlayerState, type Stage, music, pixels, preview, scene, silence } from "../../../core/stage.ts";
import type { Pick } from "../paths.ts";
import { type Lit, litView } from "./view.ts";
import { Editor } from "./edit.ts";
import { alert } from "../../../components/alert/alert.ts";
import { element, typing } from "../../../core/dom.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { inspector } from "./inspector.ts";
import { loading } from "../../../components/loading/loading.ts";
import { normalize } from "../layout/lamp.ts";
import { open as openRoom } from "../layout/model.ts";
import { remove } from "./clips.ts";
import { sceneTools } from "./save.ts";
import { split } from "./split.ts";
import { t } from "../../../core/i18n.ts";
import { timeline } from "./timeline.ts";

export interface SceneContext {
  stage: Stage;
  devices: Fixture[];
  library: Library;
  /** The scene to edit. */
  pick: Pick;
  /** The `faults` of each player state. */
  faults: (faults: unknown[]) => void;
  /** The place of undo, redo and Save, in the title of the page. */
  tools: HTMLElement;
}

/** The parts of the open scene. */
function mountScene(editor: Editor, clock: Clock, slots: { side: HTMLElement; bottom: HTMLElement }, devices: Fixture[], signal: AbortSignal): void {
  const line = timeline(editor, clock, signal);
  slots.bottom.replaceChildren(line.root);
  const choices = {
    bands: editor.music.bands.length > 0 ? editor.music.bands : ["rms"],
    events: editor.music.events,
    lights: devices.map((d): [string, string] => [d.id, d.name ?? d.sku ?? d.id]),
  };
  const draw = (): void => {
    inspector(slots.side, editor, choices);
  };
  const off = editor.on(draw);
  draw();
  signal.addEventListener("abort", off);
  // On `document`: the listener of the player bar on `window` runs after it, and skips a prevented Space.
  document.addEventListener("keydown", (event) => {
    if (typing(event)) return;
    if (event.key === " ") {
      event.preventDefault();
      void toggle(clock, editor);
    } else if (event.key === "Delete" || event.key === "Backspace") {
      remove(editor);
    }
  }, { signal });
  let frame = 0;
  const loop = (): void => {
    line.playhead(clock.holds(editor) ? clock.now() : 0, clock.state === "playing");
    frame = requestAnimationFrame(loop);
  };
  frame = requestAnimationFrame(loop);
  signal.addEventListener("abort", () => {
    cancelAnimationFrame(frame);
  });
}

async function editorOf(pick: Pick, ctx: SceneContext): Promise<Editor> {
  if (pick.track === null) {
    const data = await scene(null, pick.scene);
    return new Editor(null, pick.scene, data, silence(data.duration ?? 0), ctx.library);
  }
  const track = ctx.library.tracks.find((item) => item.id === pick.track);
  if (!track) throw new Error(`no track ${pick.track}`);
  const [data, notes] = await Promise.all([scene(track.id, pick.scene), music(track.id)]);
  return new Editor(track, pick.scene, data, notes, ctx.library);
}

async function openScene(pick: Pick, ctx: SceneContext, clock: Clock): Promise<Editor> {
  const editor = await editorOf(pick, ctx);
  await prepare(clock, editor).catch((error: unknown) => {
    faultToast(error, t("stage.play.failed"));
  });
  return editor;
}

/** The view of the room, lit by the preview of the player, which also moves the clock. */
function lights(center: HTMLElement, ctx: SceneContext, clock: Clock, signal: AbortSignal): Lit {
  const lit = litView(center, signal);
  const room = ctx.stage.room;
  pixels(room)
    .then(lit.pixels)
    .catch((error: unknown) => {
      faultToast(error, t("stage.pixels.failed"));
    });
  const state = (next: PlayerState): void => {
    clock.set(next);
    ctx.faults(next.faults);
  };
  preview({ frame: lit.frame, state }, signal);
  return lit;
}

export function sceneMode(host: HTMLElement, ctx: SceneContext, signal: AbortSignal): void {
  openRoom(ctx.stage, ctx.devices, normalize);
  const root = element("div", "stage-scene-mode");
  const center = element("div", "stage-area");
  const side = element("aside", "stage-side");
  const bottom = element("div", "stage-bottom");
  const clock = new Clock();
  const lit = lights(center, ctx, clock, signal);
  root.append(center, side, split(root, lit.fit, signal), bottom);
  host.append(root);
  stopOnLeave(clock, signal);
  bottom.append(loading({ block: true }));
  openScene(ctx.pick, ctx, clock)
    .then((editor) => {
      if (signal.aborted) return;
      sceneTools(ctx.tools, editor, clock, signal);
      mountScene(editor, clock, { side, bottom }, ctx.devices, signal);
    })
    .catch((error: unknown) => {
      if (!signal.aborted) bottom.replaceChildren(alert({ tone: "error", title: t("stage.scene.failed"), failure: error }));
    });
}
