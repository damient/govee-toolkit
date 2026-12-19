import {
  type BasicScene,
  basicScenes,
  deleteBasicScene,
  onActiveScene,
  pressBasicScene,
  setFavorite,
  updateBasicScene,
} from "../../core/basic-scenes.ts";
import { EDIT, MUSIC, PAUSE, STAR, icon } from "../../components/icon/icon.ts";
import { type Context, actions, card, deleteItem, nameEnd, starButton } from "./cards.ts";
import type { Player } from "../../core/library.ts";
import { NO_MARK, basicMark } from "../../core/marks.ts";
import { paintMark } from "./active.ts";
import { askScene } from "../home/scene-form.ts";
import { sceneArt } from "../../components/scene-art/scene-art.ts";
import { onPlayerState, playerState } from "../../shell/player.ts";
import { failedToasts, faultToast } from "../../components/toast/toast.ts";
import type { MenuItem } from "../../components/menu/menu.ts";
import { t } from "../../core/i18n.ts";

async function play(scene: BasicScene, context: Context): Promise<Player> {
  const { player, failed, lights } = await pressBasicScene(scene);
  failedToasts(failed, context.light);
  context.played?.(lights);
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
  const { id, room: _room, track: _track, repeat: _repeat, ...kept } = scene;
  try {
    await updateBasicScene(id, { ...kept, ...fields });
    context.reload();
  } catch (failure) {
    faultToast(failure, scene.name);
  }
}

function musicMark(node: HTMLElement): void {
  const note = icon(MUSIC);
  note.setAttribute("aria-label", t("scene.music"));
  nameEnd(node, note);
}

/** While the player holds the track of the active scene alone, a click pauses or resumes it. */
function paint(node: HTMLElement): void {
  const scene = basicScenes().find((item) => item.id === node.dataset["basicScene"]);
  paintMark(node, scene === undefined ? NO_MARK : basicMark(scene, playerState()));
}

// One listener for every card: a card that leaves the page leaves no listener behind.
const paintAll = (): void => {
  for (const node of document.querySelectorAll<HTMLElement>("[data-basic-scene]")) paint(node);
};
onActiveScene(paintAll);
onPlayerState(paintAll);

export function basicSceneCard(scene: BasicScene, context: Context, star = true): HTMLLIElement {
  const change: MenuItem = { text: t("scene.edit"), icon: EDIT, run: () => void edit(scene, context) };
  const favorite: MenuItem = {
    text: t(scene.favorite === true ? "scene.favorite.remove" : "scene.favorite.add"),
    icon: STAR,
    run: () => void favor(scene, context),
  };
  const remove = deleteItem(scene.name, "scene.delete.body", () => deleteBasicScene(scene.id), context);
  const run = { label: t("library.play.name", { name: scene.name }), run: () => play(scene, context) };
  const node = card(sceneArt(scene), scene.name, "", actions(scene.name, favorite, change, remove), run);
  node.dataset["basicScene"] = scene.id;
  if (scene.track !== undefined) {
    node.dataset["track"] = scene.track;
    musicMark(node);
    const pause = icon(PAUSE);
    pause.classList.add("library-pause");
    // Before the Play icon, which the styles of a card find as the last one.
    node.querySelector(".library-art > svg:last-child")?.before(pause);
  }
  paint(node);
  if (star) node.append(starButton(scene.favorite === true, () => favor(scene, context)));
  return node;
}
