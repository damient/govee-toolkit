import {
  type EffectModule,
  type SceneEntry,
  type Track,
  deleteEffect,
  deleteScene,
  deleteTrack,
  effectFile,
  playScene,
} from "../../core/library.ts";
import { EDIT, TRASH, icon } from "../../components/icon/icon.ts";
import { type Key, t } from "../../core/i18n.ts";
import { ask } from "../../components/modal/modal.ts";
import { clock } from "../../core/time.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { menu } from "../../components/menu/menu.ts";
import { notifyPlayer } from "../../shell/player.ts";
import { sceneHref } from "../stage/paths.ts";

export const MUSIC = "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z";
export const SCENE = "M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM4 9h16M8 4v5M16 4v5";
export const MODULE = "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5";
const PLAY = "M7 4v16l13-8z";
const EXPORT = "M12 4v12M7 11l5 5 5-5M5 20h14";

/** What a row needs from the page. */
export interface Context {
  /** The name of a room ID, or the ID when no room has it. */
  room: (id: string) => string;
  /** Read the library again. */
  reload: () => void;
}

function row(mark: string, name: string, meta: string, ...end: HTMLElement[]): HTMLLIElement {
  const li = element("li", "library-row");
  const badge = element("span", "library-mark");
  badge.append(icon(mark));
  const text = element("div", "library-text");
  text.append(element("span", "library-name", name), element("span", "library-meta", meta));
  li.append(badge, text, ...end);
  return li;
}

/** Ask, then run `remove`. A failure shows in a toast named `name`. */
async function confirmDelete(name: string, body: Key, remove: () => Promise<void>, context: Context): Promise<void> {
  const sure = await ask({
    icon: TRASH,
    title: t("library.delete.title", { name }),
    body: t(body),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("library.delete"), value: true, primary: true },
    ],
  });
  if (!sure) return;
  try {
    await remove();
    context.reload();
  } catch (failure) {
    faultToast(failure, name);
  }
}

const deleteItem = (name: string, body: Key, remove: () => Promise<void>, context: Context): HTMLElement =>
  menu({
    label: t("library.actions", { name }),
    items: [{ text: t("library.delete"), icon: TRASH, tone: "danger", run: () => void confirmDelete(name, body, remove, context) }],
  });

export function trackRow(track: Track, context: Context): HTMLLIElement {
  const count = track.scenes.length;
  const scenes = count === 1 ? t("library.scenes.one") : t("library.scenes.other", { count: String(count) });
  const meta = track.error === null ? `${clock(track.duration)} · ${scenes}` : t("library.broken");
  return row(MUSIC, track.title, meta, deleteItem(track.title, "library.delete.track", () => deleteTrack(track.id), context));
}

function playButton(track: Track, scene: SceneEntry): HTMLButtonElement {
  const button = element("button", "button xs");
  button.type = "button";
  button.append(icon(PLAY), t("library.play"));
  button.addEventListener("click", () => {
    button.disabled = true;
    playScene(track.id, scene.id)
      .then(notifyPlayer, (failure: unknown) => {
        faultToast(failure, scene.name);
      })
      .finally(() => {
        button.disabled = false;
      });
  });
  return button;
}

function editLink(track: Track, scene: SceneEntry): HTMLAnchorElement {
  const link = element("a", "icon-button");
  link.href = sceneHref(scene.room, { track: track.id, scene: scene.id });
  link.title = t("library.edit");
  link.setAttribute("aria-label", t("library.edit"));
  link.append(icon(EDIT));
  return link;
}

export function sceneRow(track: Track, scene: SceneEntry, context: Context): HTMLLIElement {
  const remove = deleteItem(scene.name, "library.delete.scene", () => deleteScene(track.id, scene.id), context);
  if (scene.error !== null) return row(SCENE, scene.name, t("library.broken"), remove);
  const meta = `${track.title} · ${context.room(scene.room)}`;
  return row(SCENE, scene.name, meta, editLink(track, scene), playButton(track, scene), remove);
}

function download(module: EffectModule): void {
  const link = document.createElement("a");
  link.href = effectFile(module.id);
  link.download = `${module.id}.luau`;
  link.click();
}

export function effectRow(module: EffectModule, context: Context): HTMLLIElement {
  const names = module.effects.map((effect) => effect.name).join(", ");
  const facts = module.version === "" ? names : `${module.version} · ${names}`;
  const meta = module.error === null ? facts : t("library.broken");
  const actions = menu({
    label: t("library.actions", { name: module.name }),
    items: [
      { text: t("library.export"), icon: EXPORT, run: () => { download(module); } },
      {
        text: t("library.delete"),
        icon: TRASH,
        tone: "danger",
        run: () => void confirmDelete(module.name, "library.delete.effect", () => deleteEffect(module.id), context),
      },
    ],
  });
  return row(MODULE, module.name, meta, actions);
}
