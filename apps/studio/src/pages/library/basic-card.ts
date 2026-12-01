import { type BasicScene, deleteBasicScene, playBasicScene, setFavorite, updateBasicScene } from "../../core/basic-scenes.ts";
import { EDIT, STAR, icon } from "../../components/icon/icon.ts";
import { type Context, actions, card, deleteItem } from "./cards.ts";
import type { Player } from "../../core/library.ts";
import { askScene } from "../home/scene-form.ts";
import { sceneArt } from "../../components/scene-art/scene-art.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { lightFault } from "../../components/fault/fault.ts";
import type { MenuItem } from "../../components/menu/menu.ts";
import { t } from "../../core/i18n.ts";

async function play(scene: BasicScene, context: Context): Promise<Player> {
  const { player, failed } = await playBasicScene(scene);
  for (const outcome of failed) faultToast(lightFault(outcome.error), context.light(outcome.id));
  return player;
}

async function favor(scene: BasicScene, context: Context): Promise<void> {
  try {
    await setFavorite(scene, scene.favorite !== true);
    context.reload();
  } catch (failure) {
    faultToast(failure, scene.name);
  }
}

async function edit(scene: BasicScene, context: Context): Promise<void> {
  const fields = await askScene(t("scene.edit.title", { name: scene.name }), scene);
  if (fields === null) return;
  const { id, track: _track, repeat: _repeat, ...kept } = scene;
  try {
    await updateBasicScene(id, { ...kept, ...fields });
    context.reload();
  } catch (failure) {
    faultToast(failure, scene.name);
  }
}

function meta(scene: BasicScene, context: Context): string {
  const count = scene.lights.length;
  const parts = [count === 1 ? t("scene.lights.one") : t("scene.lights.other", { count: String(count) })];
  if (scene.room !== undefined) parts.push(context.room(scene.room));
  const title = scene.track === undefined ? null : context.track(scene.track);
  if (title !== null) parts.push(scene.repeat ? t("scene.meta.loop", { title }) : title);
  return parts.join(" · ");
}

export function basicSceneCard(scene: BasicScene, context: Context): HTMLLIElement {
  const change: MenuItem = { text: t("scene.edit"), icon: EDIT, run: () => void edit(scene, context) };
  const star: MenuItem = {
    text: t(scene.favorite === true ? "scene.favorite.remove" : "scene.favorite.add"),
    icon: STAR,
    run: () => void favor(scene, context),
  };
  const remove = deleteItem(scene.name, "scene.delete.body", () => deleteBasicScene(scene.id), context);
  const run = { label: t("library.play.name", { name: scene.name }), run: () => play(scene, context) };
  const node = card(sceneArt(scene), scene.name, meta(scene, context), actions(scene.name, star, change, remove), run);
  if (scene.favorite === true) {
    const mark = icon(STAR);
    mark.classList.add("library-star");
    mark.setAttribute("aria-label", t("scene.favorite"));
    node.append(mark);
  }
  return node;
}
