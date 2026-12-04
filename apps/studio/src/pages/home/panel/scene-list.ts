import { type LightScene, lightScenes } from "../../../core/light-scenes.ts";
import type { Change } from "../../../core/control.ts";
import { SPARKLES } from "../../../components/icon/icon.ts";
import type { Tab } from "./tabs.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

/** Above this count, a field filters the list. */
const FILTER_FROM = 12;

function groups(list: LightScene[]): Map<string, LightScene[]> {
  const map = new Map<string, LightScene[]>();
  for (const scene of list) map.set(scene.category, [...(map.get(scene.category) ?? []), scene]);
  return map;
}

function filterField(find: (query: string) => void): HTMLInputElement {
  const input = element("input", "panel-scene-find");
  input.type = "search";
  input.placeholder = t("panel.scene.find");
  input.setAttribute("aria-label", t("panel.scene.find"));
  input.addEventListener("input", () => {
    find(input.value.trim().toLowerCase());
  });
  return input;
}

function sceneButton(scene: LightScene, play: (scene: LightScene) => void): HTMLButtonElement {
  const button = element("button", "panel-scene", scene.name);
  button.type = "button";
  button.title = scene.name;
  button.dataset["code"] = String(scene.code);
  button.addEventListener("click", () => {
    play(scene);
  });
  return button;
}

/** One section per category, with the scenes whose name or category holds `query`. */
function sections(scenes: LightScene[], query: string, play: (scene: LightScene) => void): HTMLElement[] {
  return [...groups(scenes)].flatMap(([category, members]) => {
    const kept = members.filter(
      (scene) => query === "" || scene.name.toLowerCase().includes(query) || category.toLowerCase().includes(query),
    );
    if (kept.length === 0) return [];
    const section = element("section", "panel-scene-group");
    const grid = element("div", "panel-scene-grid");
    grid.append(...kept.map((scene) => sceneButton(scene, play)));
    section.append(element("h3", "panel-label", category), grid);
    return [section];
  });
}

/** The tab shows once the list holds a scene. A list that does not load leaves the tab hidden. */
export function scenesTab(
  id: string,
  run: (change: Change) => Promise<void>,
  fail: (failure: unknown) => void,
  shown: (on: boolean) => void,
): Tab {
  const node = element("div", "panel-pane panel-scenes");
  const list = element("div", "panel-scene-groups");
  /** The code of the last scene that the light took. */
  let playing: number | null = null;
  const press = (): void => {
    for (const button of list.querySelectorAll<HTMLButtonElement>(".panel-scene"))
      button.setAttribute("aria-pressed", String(button.dataset["code"] === String(playing)));
  };
  const play = (scene: LightScene): void => {
    run({ scene: String(scene.code) }).then(() => {
      playing = scene.code;
      press();
    }, fail);
  };
  const draw = (scenes: LightScene[], query: string): void => {
    list.replaceChildren(...sections(scenes, query, play));
    press();
  };
  lightScenes(id).then(
    (scenes) => {
      if (scenes.length >= FILTER_FROM) node.append(filterField((query) => { draw(scenes, query); }));
      node.append(list);
      draw(scenes, "");
      shown(scenes.length > 0);
    },
    () => {
      shown(false);
    },
  );
  return { id: "scenes", icon: SPARKLES, label: t("panel.tab.scenes"), node, hidden: true };
}
