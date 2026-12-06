import {
  type BasicScene,
  activeScene,
  basicScenes,
  holdsTrack,
  loadBasicScenes,
  onActiveScene,
  onBasicScenes,
  pressBasicScene,
  showsScene,
} from "../../core/basic-scenes.ts";
import { type StageFavorite, holdsStage, loadStageFavorites, onStageFavorites, pressStageScene, stageFavorites } from "../../core/stage-favorites.ts";
import { MUSIC } from "../library/cards.ts";
import { PAUSE, icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { lightFault } from "../../components/fault/fault.ts";
import { listen } from "../../core/events.ts";
import { notifyPlayer, onPlayerState, playerState } from "../../shell/player.ts";
import { sceneArt, seededArt } from "../../components/scene-art/scene-art.ts";
import { t } from "../../core/i18n.ts";

/** The favorite scenes of the panel: the scenes of Home, then the scenes of Stage. */
export interface PanelScenes {
  node: HTMLElement;
  /** Read the scenes again. A read that fails keeps the list as it is. */
  load: () => void;
}

/** What a row shows of the player. */
interface Mark {
  active: boolean;
  playing: boolean;
}

interface Row {
  node: HTMLButtonElement;
  mark: () => Mark;
}

function load(): void {
  loadBasicScenes().catch(() => null);
  loadStageFavorites().catch(() => null);
}

function basicMark(scene: BasicScene): Mark {
  const player = playerState();
  const active = showsScene(scene, player);
  return { active, playing: active && holdsTrack(scene, player) && player.state === "playing" };
}

/** A scene of Home that plays takes the mark from the scene of Stage. */
function stageMark(item: StageFavorite): Mark {
  const player = playerState();
  const active = activeScene() === null && holdsStage(player, item);
  return { active, playing: active && player?.state === "playing" };
}

function button(art: HTMLElement, name: string, music: boolean, run: () => void): HTMLButtonElement {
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
  node.addEventListener("click", run);
  return node;
}

function basicRow(scene: BasicScene, light: (id: string) => string): Row {
  const run = (): void => {
    pressBasicScene(scene).then(
      ({ player, failed }) => {
        notifyPlayer(player);
        for (const outcome of failed) faultToast(lightFault(outcome.error), light(outcome.id));
      },
      (failure: unknown) => {
        faultToast(failure, scene.name);
      },
    );
  };
  return { node: button(sceneArt(scene), scene.name, scene.track !== undefined, run), mark: () => basicMark(scene) };
}

function stageRow(item: StageFavorite): Row {
  const run = (): void => {
    pressStageScene(item).then(notifyPlayer, (failure: unknown) => {
      faultToast(failure, item.name);
    });
  };
  const art = seededArt((item.track ?? "") + item.id);
  return { node: button(art, item.name, item.track !== null, run), mark: () => stageMark(item) };
}

/** `light` gives the name of a device ID. */
export function panelScenes(light: (id: string) => string): PanelScenes {
  const list = element("div", "tray-scenes-list");
  const node = element("section", "tray-scenes");
  node.setAttribute("aria-label", t("scene.favorites"));
  node.append(list);
  let rows: Row[] = [];
  const paint = (): void => {
    for (const row of rows) {
      const { active, playing } = row.mark();
      row.node.classList.toggle("active", active);
      row.node.classList.toggle("playing", playing);
    }
  };
  const draw = (): void => {
    const basic = basicScenes().filter((scene) => scene.favorite === true);
    rows = [...basic.map((scene) => basicRow(scene, light)), ...stageFavorites().map((item) => stageRow(item))];
    node.hidden = rows.length === 0;
    list.replaceChildren(...rows.map((row) => row.node));
    paint();
  };
  onBasicScenes(draw);
  onStageFavorites(draw);
  onActiveScene(paint);
  onPlayerState(paint);
  listen((event) => {
    if (event.kind === "changed" && (event.what === "library" || event.what === "all")) loadStageFavorites().catch(() => null);
  });
  draw();
  return { node, load };
}
