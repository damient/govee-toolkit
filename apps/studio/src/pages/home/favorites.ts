import "../library/library.css";
import { basicScenes, loadBasicScenes, onBasicScenes } from "../../core/basic-scenes.ts";
import type { Context } from "../library/cards.ts";
import { basicSceneCard } from "../library/basic-card.ts";
import { element } from "../../core/dom.ts";
import { grid } from "../library/grid.ts";
import { t } from "../../core/i18n.ts";

/** The favorite scenes, above the lights. */
export interface Favorites {
  node: HTMLElement;
  /** Read the scenes again. A read that fails keeps the section as it is. */
  load: () => void;
  /** Draw the cards again, after a change of the names. */
  draw: () => void;
  /** Stop the watch of the list. */
  stop: () => void;
}

function load(): void {
  loadBasicScenes().catch(() => null);
}

/** The cards are the cards of the Library. `names` gives the names of the IDs that a card shows. */
export function favorites(names: Omit<Context, "reload">): Favorites {
  const node = element("section", "home-section");
  const context: Context = { ...names, reload: load };
  const draw = (): void => {
    const list = basicScenes().filter((scene) => scene.favorite === true);
    node.hidden = list.length === 0;
    const [cards] = grid(list.map((scene) => basicSceneCard(scene, context)));
    node.replaceChildren(element("h2", "home-heading", t("scene.favorites")), cards);
  };
  draw();
  return { node, load, draw, stop: onBasicScenes(draw) };
}
