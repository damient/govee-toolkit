import {
  type BasicScene,
  activeScene,
  deleteBasicScene,
  onActiveScene,
  pressBasicScene,
  setFavorite,
  updateBasicScene,
} from "../../core/basic-scenes.ts";
import { EDIT, PAUSE, STAR, icon } from "../../components/icon/icon.ts";
import { type Context, MUSIC, actions, card, deleteItem } from "./cards.ts";
import { element } from "../../core/dom.ts";
import type { Player } from "../../core/library.ts";
import { askScene } from "../home/scene-form.ts";
import { sceneArt } from "../../components/scene-art/scene-art.ts";
import { onPlayerState, playerState } from "../../shell/player.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { lightFault } from "../../components/fault/fault.ts";
import type { MenuItem } from "../../components/menu/menu.ts";
import { t } from "../../core/i18n.ts";

async function play(scene: BasicScene, context: Context): Promise<Player> {
  const { player, failed } = await pressBasicScene(scene);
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

/** The track of the scene, or nothing: the card shows no count of lights and no room. */
/** A music note after the name of a scene that has a track. */
function musicMark(node: HTMLElement): void {
  const name = node.querySelector(".library-name");
  if (name === null) return;
  const row = element("span", "library-title");
  const note = icon(MUSIC);
  note.classList.add("library-note");
  note.setAttribute("aria-label", t("scene.music"));
  name.replaceWith(row);
  row.append(name, note);
}

/**
 * Mark the active scene. Its card is `playing` or `paused` while the player
 * holds its track alone, and a click then pauses or resumes the track.
 */
function paint(node: HTMLElement): void {
  const on = node.dataset["basicScene"] === activeScene();
  const player = playerState();
  const track = node.dataset["track"];
  const held = on && track !== undefined && player !== null && player.track === track && player.scene === null;
  node.classList.toggle("active", on);
  node.classList.toggle("playing", held && player.state === "playing");
  node.classList.toggle("paused", held && player.state === "paused");
}

// One listener for every card: a card that leaves the page leaves no listener behind.
const paintAll = (): void => {
  for (const node of document.querySelectorAll<HTMLElement>("[data-basic-scene]")) paint(node);
};
onActiveScene(paintAll);
onPlayerState(paintAll);

/** `star` marks a favorite. Home leaves it out: every scene there is a favorite. */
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
  if (star && scene.favorite === true) {
    const mark = icon(STAR);
    mark.classList.add("library-star");
    mark.setAttribute("aria-label", t("scene.favorite"));
    node.append(mark);
  }
  return node;
}
