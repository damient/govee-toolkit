import { onBasicScenes } from "../../core/basic-scenes.ts";
import type { Context } from "../../components/cards/cards.ts";
import { basicSceneCard } from "../../components/cards/basic-card.ts";
import { element } from "../../core/dom.ts";
import { grid } from "../../components/cards/grid.ts";
import { t } from "../../core/i18n.ts";
import { favoriteScenes, loadFavorites, onStageFavorites, stageFavorites } from "../../core/stage-favorites.ts";
import { stageFavoriteCard } from "./stage-favorite.ts";

export interface Favorites {
  node: HTMLElement;
  /** Read the scenes again. A read that fails keeps the section as it is. */
  load: () => void;
  stop: () => void;
}

/** `names` gives the names of the IDs that a card shows. */
export function favorites(names: Omit<Context, "reload">): Favorites {
  const node = element("section", "home-section home-favorites");
  const context: Context = { ...names, reload: loadFavorites };
  const draw = (): void => {
    const list = favoriteScenes();
    const stage = stageFavorites();
    node.hidden = list.length === 0 && stage.length === 0;
    // A play draws the row again: it keeps its scroll.
    const left = node.querySelector(".library-grid")?.scrollLeft ?? 0;
    const [cards] = grid([...list.map((scene) => basicSceneCard(scene, context, false)), ...stage.map((item) => stageFavoriteCard(item))]);
    cards.classList.add("library-row");
    node.replaceChildren(element("h2", "home-heading", t("scene.favorites")), cards);
    cards.scrollLeft = left;
  };
  draw();
  const stops = [
    onBasicScenes(draw),
    onStageFavorites(draw),
  ];
  return {
    node,
    load: loadFavorites,
    stop() {
      for (const stop of stops) stop();
    },
  };
}
