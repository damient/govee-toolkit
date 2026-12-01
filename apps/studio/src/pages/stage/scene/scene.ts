// The live editor: the lit view, the inspector and the timeline of one scene of the room.

import { Clock, prepare, reload as reloadPlayer, stopOnLeave, toggle } from "./clock.ts";
import { type Fixture, type Library, type PlayerState, type Stage, music, pixels, preview, scene, silence } from "../../../core/stage.ts";
import { type Pick, hasScenes, scenePicker } from "./picker.ts";
import { litView } from "./view.ts";
import { Editor } from "./edit.ts";
import { alert } from "../../../components/alert/alert.ts";
import { element, typing } from "../../../core/dom.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { inspector } from "./inspector.ts";
import { loading } from "../../../components/loading/loading.ts";
import { normalize } from "../layout/lamp.ts";
import { open as openRoom } from "../layout/model.ts";
import { remove } from "./clips.ts";
import { t } from "../../../core/i18n.ts";
import { timeline } from "./timeline.ts";

export interface SceneContext {
  stage: Stage;
  devices: Fixture[];
  library: Library;
  /** The scene to open first: a deep link, or the last one of the room. */
  pick: Pick | null;
  /** Each scene that opens, for the address of the page. */
  opened: (pick: Pick | null) => void;
  /** The `faults` of each player state. */
  faults: (faults: unknown[]) => void;
  /** The place of the scene picker, in the title of the page. */
  picker: HTMLElement;
}

/** The parts of one open scene. They go when another scene opens. */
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
  const off = editor.on((change) => {
    if (change === "duration") void reloadPlayer(clock, editor);
    draw();
  });
  draw();
  signal.addEventListener("abort", () => {
    off();
    editor.flush();
  });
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
function lights(center: HTMLElement, ctx: SceneContext, clock: Clock, signal: AbortSignal): void {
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
}

function known(shelf: Library, pick: Pick | null): pick is Pick {
  if (pick === null) return false;
  if (pick.track === null) return shelf.scenes.some((s) => s.id === pick.scene);
  return shelf.tracks.some((track) => track.id === pick.track && track.scenes.some((s) => s.id === pick.scene));
}

export function sceneMode(host: HTMLElement, ctx: SceneContext, signal: AbortSignal): void {
  openRoom(ctx.stage, ctx.devices, normalize);
  const root = element("div", "stage-scene-mode");
  const center = element("div", "stage-area");
  const side = element("aside", "stage-side");
  const bottom = element("div", "stage-bottom");
  root.append(center, side, bottom);
  host.append(root);
  const clock = new Clock();
  let current: Pick | null = null;
  let shown = new AbortController();
  signal.addEventListener("abort", () => {
    shown.abort();
  });

  const list = (): void => {
    ctx.picker.replaceChildren(scenePicker(ctx.library, ctx.stage.room, current, (pick) => void show(pick)));
  };
  const show = async (pick: Pick | null): Promise<void> => {
    shown.abort();
    shown = new AbortController();
    const mine = shown.signal;
    current = pick;
    ctx.opened(pick);
    list();
    side.replaceChildren();
    if (!pick) {
      const hint = hasScenes(ctx.library, ctx.stage.room) ? "stage.scene.pick" : "stage.scenes.none";
      bottom.replaceChildren(element("p", "stage-quiet stage-pick", t(hint)));
      return;
    }
    bottom.replaceChildren(loading({ block: true }));
    try {
      const editor = await openScene(pick, ctx, clock);
      if (mine.aborted) return;
      mountScene(editor, clock, { side, bottom }, ctx.devices, mine);
    } catch (error) {
      if (!mine.aborted) bottom.replaceChildren(alert({ tone: "error", title: t("stage.scene.failed"), failure: error }));
    }
  };

  lights(center, ctx, clock, signal);
  stopOnLeave(clock, signal);
  void show(known(ctx.library, ctx.pick) ? ctx.pick : null);
}
