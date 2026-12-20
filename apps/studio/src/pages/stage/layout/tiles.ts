import "./tiles.css";
import type { Kind, Solid } from "./furniture.ts";
import type { Foliage, Leaf } from "../../../core/stage.ts";
import { element } from "../../../core/dom.ts";
import { icon } from "../../../components/icon/icon.ts";

const CUBE = "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9";

export const KIND_ICONS: Record<Kind, string> = {
  block: CUBE,
  screen: "M4 5h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM9 21h6M12 17v4",
  shelf: "M5 3v18M19 3v18M5 4h14M5 9.3h14M5 14.6h14M5 20h14",
  chair: "M7 3v18M7 13h10v8",
  sofa: "M5 10V7a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v3M3 12a2 2 0 0 1 4 0v2h10v-2a2 2 0 0 1 4 0v5H3zM5 17v2M19 17v2",
  tree: "M12 3l6 8h-3l4 6H5l4-6H6zM12 17v4",
  camera: "M3 8a1 1 0 0 1 1-1h3l1.5-2h7L17 7h3a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1zM12 16a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
};

export const SOLID_ICONS: Record<Solid, string> = {
  box: CUBE,
  cylinder: "M5 6a7 2.5 0 1 0 14 0a7 2.5 0 1 0-14 0zM5 6v12a7 2.5 0 0 0 14 0V6",
  sphere: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12a9 3 0 0 0 18 0",
};

export const FOLIAGE_ICONS: Record<Foliage, string> = {
  round: SOLID_ICONS.sphere,
  cone: "M12 3L5 18M12 3l7 15M5 18a7 2.5 0 0 0 14 0",
  cylinder: SOLID_ICONS.cylinder,
  box: CUBE,
};

export const LEAF_ICONS: Record<Leaf, string> = {
  broad: "M5 19C5 10 11 5 19 5c0 8-5 14-14 14zM5 19l8-8",
  needle: "M12 3v18M12 7L7 4M12 7l5-3M12 11L6 8M12 11l6-3M12 15l-6-3M12 15l6-3M12 19l-5-3M12 19l5-3",
};

export interface Tile<V extends string> {
  value: V;
  label: string;
  icon: string;
  disabled?: boolean;
}

let count = 0;

/** A group of radio tiles, each an icon over its name. */
export function tiles<V extends string>(title: string, items: readonly Tile<V>[], value: V, change: (value: V) => void): HTMLElement {
  const name = `stage-tiles-${String((count += 1))}`;
  const box = element("div", "stage-field wide stage-tiles-field");
  const group = element("div", "stage-tiles");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", title);
  for (const item of items) {
    const tile = element("label", "stage-tile");
    const input = element("input", "");
    Object.assign(input, { type: "radio", name, value: item.value, checked: item.value === value, disabled: item.disabled === true });
    input.addEventListener("change", () => {
      if (input.checked) change(item.value);
    });
    tile.append(input, icon(item.icon), element("span", "stage-tile-name", item.label));
    group.append(tile);
  }
  box.append(element("span", "line-name", title), group);
  return box;
}
