// The scenes of the room, by track: open, copy, delete, and a new scene for a track.

import { type Library, createScene, deleteScene } from "../../../core/stage.ts";
import { faultToast, toast } from "../../../components/toast/toast.ts";
import { PLUS, TRASH, icon } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { menu } from "../../../components/menu/menu.ts";
import type { Pick } from "../paths.ts";
import { t } from "../../../core/i18n.ts";

const COPY = "M8 8h11v11H8zM5 15H4V4h11v1";

export type { Pick } from "../paths.ts";

export interface ListActions {
  open: (pick: Pick) => void;
  /** Read the library again, and draw the list. */
  reload: () => Promise<void>;
}

async function create(track: string, body: { name: string; room: string } | { from: string }, actions: ListActions): Promise<void> {
  try {
    const scene = await createScene(track, body);
    await actions.reload();
    actions.open({ track, scene });
  } catch (error) {
    faultToast(error, t("stage.scene.create.failed"));
  }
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
  if (library.tracks.length > 0) {
    const add = menu({
      label: t("stage.scene.new"),
      items: library.tracks.map((track) => ({
        text: track.title,
        icon: PLUS,
        run: () => void create(track.id, { name: track.title, room }, actions),
      })),
    });
    add.querySelector(".menu-button svg")?.replaceWith(icon(PLUS));
    head.append(add);
  }
  box.append(head);
  let count = 0;
  for (const track of library.tracks) {
    for (const scene of track.scenes.filter((s) => s.room === room)) {
      count += 1;
      const pick = { track: track.id, scene: scene.id };
      const item = element("div", "stage-scene");
      const open = element("button", "stage-scene-open");
      open.type = "button";
      const here = current?.track === track.id && current.scene === scene.id;
      if (here) open.setAttribute("aria-current", "true");
      open.append(element("span", "stage-scene-name", scene.name), element("span", "stage-scene-track", track.title));
      open.addEventListener("click", () => {
        actions.open(pick);
      });
      const more = menu({
        label: t("stage.scene.actions", { name: scene.name }),
        items: [
          { text: t("stage.scene.copy"), icon: COPY, run: () => void create(track.id, { from: scene.id }, actions) },
          { text: t("stage.scene.delete"), icon: TRASH, tone: "danger", run: () => void trash(pick, scene.name, actions) },
        ],
      });
      item.append(open, more);
      box.append(item);
    }
  }
  if (count === 0) box.append(element("p", "stage-quiet", t(library.tracks.length > 0 ? "stage.scenes.none" : "stage.scenes.notracks")));
  return box;
}
