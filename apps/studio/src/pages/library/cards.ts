import {
  type EffectModule,
  type SceneEntry,
  type Track,
  deleteEffect,
  deleteScene,
  deleteTrack,
  effectFile,
  playScene,
  playTrack,
  type Player,
} from "../../core/library.ts";
import { EDIT, TRASH, icon } from "../../components/icon/icon.ts";
import { type MenuItem, menu } from "../../components/menu/menu.ts";
import { go } from "../../core/router.ts";
import { type Key, t } from "../../core/i18n.ts";
import { ask } from "../../components/modal/modal.ts";
import { clock } from "../../core/time.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { notifyPlayer } from "../../shell/player.ts";
import { type Preset, deletePreset } from "../../core/presets.ts";
import { sceneHref } from "../stage/paths.ts";
import { snapshot } from "../home/panel/presets.ts";

export const MUSIC = "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z";
export const SCENE = "M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM4 9h16M8 4v5M16 4v5";
export const MODULE = "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5";
const PLAY = "M7 4v16l13-8z";
const EXPORT = "M12 4v12M7 11l5 5 5-5M5 20h14";

/** What a card needs from the page. */
export interface Context {
  /** The name of a room ID, or the ID when no room has it. */
  room: (id: string) => string;
  /** Read the library again. */
  reload: () => void;
}

/** A card that plays: the whole card is the button. */
interface Play {
  label: string;
  run: () => Promise<Player>;
}

function playable(art: HTMLElement, text: HTMLElement, play: Play, name: string): HTMLButtonElement {
  const button = element("button", "library-play");
  button.type = "button";
  button.setAttribute("aria-label", play.label);
  art.append(icon(PLAY));
  button.append(art, text);
  button.addEventListener("click", () => {
    button.disabled = true;
    play
      .run()
      .then(notifyPlayer, (failure: unknown) => {
        faultToast(failure, name);
      })
      .finally(() => {
        button.disabled = false;
      });
  });
  return button;
}

function card(mark: string | HTMLElement, name: string, meta: string, more: HTMLElement, play?: Play): HTMLLIElement {
  const li = element("li", "library-card halo");
  const art = element("span", "library-art");
  art.append(typeof mark === "string" ? icon(mark) : mark);
  const text = element("div", "library-text");
  const label = element("span", "library-name", name);
  // The name can overflow the card.
  label.title = name;
  text.append(label, element("span", "library-meta", meta));
  more.classList.add("library-menu");
  if (play === undefined) li.append(art, text, more);
  else li.append(playable(art, text, play, name), more);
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

const deleteItem = (name: string, body: Key, remove: () => Promise<void>, context: Context): MenuItem => ({
  text: t("library.delete"),
  icon: TRASH,
  tone: "danger",
  run: () => void confirmDelete(name, body, remove, context),
});

const actions = (name: string, ...items: MenuItem[]): HTMLElement => menu({ label: t("library.actions", { name }), items });

export function trackCard(track: Track, context: Context): HTMLLIElement {
  const count = track.scenes.length;
  const scenes = count === 1 ? t("library.scenes.one") : t("library.scenes.other", { count: String(count) });
  const more = actions(track.title, deleteItem(track.title, "library.delete.track", () => deleteTrack(track.id), context));
  if (track.error !== null) return card(MUSIC, track.title, t("library.broken"), more);
  const play = { label: t("library.play.name", { name: track.title }), run: () => playTrack(track.id) };
  return card(MUSIC, track.title, `${clock(track.duration)} · ${scenes}`, more, play);
}

export function sceneCard(track: Track, scene: SceneEntry, context: Context): HTMLLIElement {
  const remove = deleteItem(scene.name, "library.delete.scene", () => deleteScene(track.id, scene.id), context);
  if (scene.error !== null) return card(SCENE, scene.name, t("library.broken"), actions(scene.name, remove));
  const edit: MenuItem = {
    text: t("library.edit"),
    icon: EDIT,
    run: () => {
      go(sceneHref(scene.room, { track: track.id, scene: scene.id }));
    },
  };
  const meta = `${track.title} · ${context.room(scene.room)}`;
  const play = { label: t("library.play.name", { name: scene.name }), run: () => playScene(track.id, scene.id) };
  return card(SCENE, scene.name, meta, actions(scene.name, edit, remove), play);
}

function download(module: EffectModule): void {
  const link = document.createElement("a");
  link.href = effectFile(module.id);
  link.download = `${module.id}.luau`;
  link.click();
}

export function effectCard(module: EffectModule, context: Context): HTMLLIElement {
  const names = module.effects.map((effect) => effect.name).join(", ");
  const facts = module.version === "" ? names : `${module.version} · ${names}`;
  const meta = module.error === null ? facts : t("library.broken");
  const save: MenuItem = { text: t("library.export"), icon: EXPORT, run: () => { download(module); } };
  const remove = deleteItem(module.name, "library.delete.effect", () => deleteEffect(module.id), context);
  return card(MODULE, module.name, meta, actions(module.name, save, remove));
}

export function presetCard(preset: Preset, context: Context): HTMLLIElement {
  const snap = snapshot(preset, null);
  snap.classList.add("library-snap");
  const meta = preset.brightness === undefined ? preset.sku : `${preset.sku} · ${String(preset.brightness)}%`;
  const remove = deleteItem(preset.name, "panel.preset.delete.body", () => deletePreset(preset.id), context);
  return card(snap, preset.name, meta, actions(preset.name, remove));
}
