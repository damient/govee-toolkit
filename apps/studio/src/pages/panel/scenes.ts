import { type BasicScene, onActiveScene, onBasicScenes, pressBasicScene } from "../../core/basic-scenes.ts";
import { type StageFavorite, favoriteScenes, loadFavorites, onStageFavorites, pressStageScene, stageFavorites } from "../../core/stage-favorites.ts";
import { type Mark, basicMark, stageMark } from "../../core/marks.ts";
import { MUSIC, PAUSE, icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { failedToasts, faultToast } from "../../components/toast/toast.ts";
import { notifyPlayer, onPlayerState, playerState } from "../../shell/player.ts";
import { sceneArt, seededArt } from "../../components/scene-art/scene-art.ts";
import { t } from "../../core/i18n.ts";

/** The favorite scenes of the panel: the scenes of Home, then the scenes of Stage. */
export interface PanelScenes {
  node: HTMLElement;
  load: () => void;
}

interface Row {
  node: HTMLButtonElement;
  mark: () => Mark;
}

/** As a card of the Library, the button waits for its press: a second click would pause what the first one loads. */
function button(art: HTMLElement, name: string, music: boolean, run: () => Promise<unknown>): HTMLButtonElement {
  const node = element("button", "tray-scene");
  node.type = "button";
  node.setAttribute("aria-label", t("library.play.name", { name }));
  const box = element("span", "tray-scene-art");
  box.append(art, icon(PAUSE));
  node.append(box, element("span", "tray-scene-name", name));
  if (music) {
    const note = icon(MUSIC);
    note.classList.add("tray-scene-music");
    note.setAttribute("aria-label", t("scene.music"));
    node.append(note);
  }
  node.addEventListener("click", () => {
    node.disabled = true;
    void run().finally(() => {
      node.disabled = false;
    });
  });
  return node;
}

function basicRow(scene: BasicScene, light: (id: string) => string): Row {
  const run = (): Promise<void> =>
    pressBasicScene(scene).then(
      ({ player, failed }) => {
        notifyPlayer(player);
        failedToasts(failed, light);
      },
      (failure: unknown) => {
        faultToast(failure, scene.name);
      },
    );
  return { node: button(sceneArt(scene), scene.name, scene.track !== undefined, run), mark: () => basicMark(scene, playerState()) };
}

function stageRow(item: StageFavorite): Row {
  const run = (): Promise<void> =>
    pressStageScene(item).then(notifyPlayer, (failure: unknown) => {
      faultToast(failure, item.name);
    });
  const art = seededArt((item.track ?? "") + item.id);
  return { node: button(art, item.name, item.track !== null, run), mark: () => stageMark(playerState(), item.track, item.id) };
}

export function panelScenes(light: (id: string) => string): PanelScenes {
  const list = element("div", "tray-scenes-list");
  const node = element("section", "tray-scenes");
  node.setAttribute("aria-label", t("scene.favorites"));
  node.append(list);
  let rows: Row[] = [];
  const paint = (): void => {
    for (const row of rows) {
      const { active, playing, paused } = row.mark();
      row.node.classList.toggle("active", active);
      row.node.classList.toggle("playing", playing);
      row.node.classList.toggle("paused", paused);
    }
  };
  const draw = (): void => {
    const basic = favoriteScenes();
    rows = [...basic.map((scene) => basicRow(scene, light)), ...stageFavorites().map((item) => stageRow(item))];
    node.hidden = rows.length === 0;
    list.replaceChildren(...rows.map((row) => row.node));
    paint();
  };
  onBasicScenes(draw);
  onStageFavorites(draw);
  onActiveScene(paint);
  onPlayerState(paint);
  draw();
  return { node, load: loadFavorites };
}
