// The scenes of the room, by track: open, copy, delete, and a new scene for a
// track or with no music.

import { type Library, type NewScene, createScene, deleteScene } from "../../../core/stage.ts";
import { faultToast, toast } from "../../../components/toast/toast.ts";
import { PLUS, TRASH, icon } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { menu } from "../../../components/menu/menu.ts";
import type { Pick } from "../paths.ts";
import { askSceneName } from "./name.ts";
import { t } from "../../../core/i18n.ts";

const COPY = "M8 8h11v11H8zM5 15H4V4h11v1";

export type { Pick } from "../paths.ts";

export interface ListActions {
  open: (pick: Pick) => void;
  /** Read the library again, and draw the list. */
  reload: () => Promise<void>;
}

/** The duration of a new scene with no music, in seconds. The inspector changes it. */
const SILENT_SECONDS = 60;

async function create(track: string | null, body: NewScene, actions: ListActions): Promise<void> {
  try {
    const scene = await createScene(track, body);
    await actions.reload();
    actions.open({ track, scene });
  } catch (error) {
    faultToast(error, t("stage.scene.create.failed"));
  }
}

/** Ask the name, then create the scene. A cancel creates nothing. */
async function named(track: string | null, start: string, body: { room: string; duration?: number }, actions: ListActions): Promise<void> {
  const name = await askSceneName(start);
  if (name !== null) await create(track, { ...body, name }, actions);
}

async function trash(pick: Pick, name: string, actions: ListActions): Promise<void> {
  try {
    await deleteScene(pick.track, pick.scene);
    toast({ tone: "success", title: t("stage.scene.deleted", { name }) });
    await actions.reload();
  } catch (error) {
    faultToast(error, name);
  }
}

export function sceneList(library: Library, room: string, current: Pick | null, actions: ListActions): HTMLElement {
  const box = element("nav", "stage-scenes");
  box.setAttribute("aria-label", t("stage.scenes"));
  const head = element("div", "stage-scenes-head");
  head.append(element("h2", "stage-section-title", t("stage.scenes")));
  const add = menu({
    label: t("stage.scene.new"),
    items: [
      ...library.tracks.map((track) => ({
        text: track.title,
        icon: PLUS,
        run: () => void named(track.id, track.title, { room }, actions),
      })),
      {
        text: t("stage.nomusic"),
        icon: PLUS,
        run: () => void named(null, t("stage.scene.new"), { room, duration: SILENT_SECONDS }, actions),
      },
    ],
  });
  add.querySelector(".menu-button svg")?.replaceWith(icon(PLUS));
  head.append(add);
  box.append(head);
  const entries = [
    ...library.tracks.flatMap((track) => track.scenes.map((scene) => ({ scene, track: track.id, meta: track.title }))),
    ...library.scenes.map((scene) => ({ scene, track: null, meta: t("stage.nomusic") })),
  ].filter((entry) => entry.scene.room === room);
  for (const { scene, track, meta } of entries) {
    const pick = { track, scene: scene.id };
    const item = element("div", "stage-scene");
    const open = element("button", "stage-scene-open");
    open.type = "button";
    if (current?.track === track && current.scene === scene.id) open.setAttribute("aria-current", "true");
    open.append(element("span", "stage-scene-name", scene.name), element("span", "stage-scene-track", meta));
    open.addEventListener("click", () => {
      actions.open(pick);
    });
    const more = menu({
      label: t("stage.scene.actions", { name: scene.name }),
      items: [
        { text: t("stage.scene.copy"), icon: COPY, run: () => void create(track, { from: scene.id }, actions) },
        { text: t("stage.scene.delete"), icon: TRASH, tone: "danger", run: () => void trash(pick, scene.name, actions) },
      ],
    });
    item.append(open, more);
    box.append(item);
  }
  if (entries.length === 0) box.append(element("p", "stage-quiet", t("stage.scenes.none")));
  return box;
}
