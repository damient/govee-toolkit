import { type LightScene, keptScenes, lightScenes, sceneIcon } from "../../../core/light-scenes.ts";
import type { Change } from "../../../core/control.ts";
import type { Marks, Shown } from "../../../core/shown.ts";
import { SPARKLES } from "../../../components/icon/icon.ts";
import type { Tab } from "./tabs.ts";
import { element } from "../../../core/dom.ts";
import { loading } from "../../../components/loading/loading.ts";
import { notice } from "../../../components/notice/notice.ts";
import { t } from "../../../core/i18n.ts";
import { sceneSender, tonePane } from "./scene-tones.ts";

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

/** An icon that does not load goes away in silence. */
function sceneImage(id: string, code: number): HTMLImageElement | null {
  const url = sceneIcon(id, String(code));
  if (url === null) return null;
  const image = element("img", "panel-scene-icon");
  image.alt = "";
  image.loading = "lazy";
  image.decoding = "async";
  image.addEventListener("error", () => {
    image.remove();
  });
  image.src = url;
  return image;
}

function sceneButton(id: string, scene: LightScene, play: (scene: LightScene) => void): HTMLButtonElement {
  const button = element("button", "panel-scene");
  const image = sceneImage(id, scene.code);
  if (image !== null) button.append(image);
  button.append(element("span", "panel-scene-name", scene.name));
  button.type = "button";
  button.title = scene.name;
  button.dataset["code"] = String(scene.code);
  button.addEventListener("click", () => {
    play(scene);
  });
  return button;
}

/** What the sections of the list share. */
interface View {
  id: string;
  play: (scene: LightScene) => void;
  /** The code of the scene that the light shows, as text. */
  now: () => string | null;
  /** The categories that the user opened. */
  opened: Set<string>;
}

function section(view: View, category: string, members: LightScene[], open: boolean): HTMLElement {
  const fold = element("details", "panel-scene-group");
  fold.open = open;
  const head = element("summary", "panel-scene-head");
  head.append(element("span", "panel-scene-category", category), element("span", "panel-scene-count", String(members.length)));
  const grid = element("div", "panel-scene-grid");
  grid.append(...members.map((scene) => sceneButton(view.id, scene, view.play)));
  fold.append(head, grid);
  fold.addEventListener("toggle", () => {
    if (fold.open) view.opened.add(category);
    else view.opened.delete(category);
  });
  return fold;
}

/**
 * One fold per category, by name, with the scenes whose name or category holds `query`. A fold is open while a
 * query is typed, when the user opened it, or when it holds the scene that the light shows.
 */
function sections(view: View, scenes: LightScene[], query: string): HTMLElement[] {
  const sorted = [...groups(scenes)];
  sorted.sort(([a], [b]) => a.localeCompare(b));
  return sorted.flatMap(([category, members]) => {
    const kept = members.filter(
      (scene) => query === "" || scene.name.toLowerCase().includes(query) || category.toLowerCase().includes(query),
    );
    if (kept.length === 0) return [];
    const playing = kept.some((scene) => String(scene.code) === view.now());
    if (playing) view.opened.add(category);
    return [section(view, category, kept, query !== "" || view.opened.has(category))];
  });
}

/** Shown while the list of the server is empty or does not load. */
function noScene(failure?: unknown): HTMLElement {
  const card = { icon: SPARKLES, title: t("panel.scene.none.title"), body: t("panel.scene.none.body"), tone: "dashed" as const };
  return notice(failure === undefined ? card : { ...card, failure });
}

/** `show` presses the scene that the light shows, or none. It sends nothing. */
export interface ScenesTab extends Tab, Marks {}

/** `playing` is what the light shows when the panel opens. */
export function scenesTab(id: string, playing: Shown | null, run: (change: Change) => Promise<void>, fail: (failure: unknown) => void): ScenesTab {
  const node = element("div", "panel-pane panel-scenes");
  const list = element("div", "panel-scene-groups");
  let shownList: LightScene[] = [];
  const { hueOf, hold, send, play } = sceneSender(run, fail);
  // Before the first draw: the fold of the scene that plays opens with the list.
  let now = hold(playing);
  const tones = tonePane(hueOf, send);
  const press = (): void => {
    for (const button of list.querySelectorAll<HTMLButtonElement>(".panel-scene"))
      button.setAttribute("aria-pressed", String(button.dataset["code"] === now));
    tones.draw(shownList.find((scene) => String(scene.code) === now));
  };
  // The panel marks the scene that the light took, with `show`.
  const view: View = { id, play, now: () => now, opened: new Set() };
  const draw = (scenes: LightScene[], query: string): void => {
    list.replaceChildren(...sections(view, scenes, query));
    press();
  };
  let query = "";
  const field = filterField((typed) => {
    query = typed;
    draw(shownList, query);
  });
  const show = (scenes: LightScene[]): void => {
    shownList = scenes;
    if (scenes.length === 0) {
      node.replaceChildren(noScene());
      return;
    }
    node.replaceChildren(...(scenes.length >= FILTER_FROM ? [field] : []), list, tones.node);
    draw(scenes, query);
  };
  const kept = keptScenes(id);
  if (kept === null || kept.length === 0) node.append(loading({ block: true }));
  else show(kept);
  lightScenes(id).then(
    (scenes) => {
      if (JSON.stringify(scenes) !== JSON.stringify(shownList)) show(scenes);
    },
    (failure: unknown) => {
      if (shownList.length === 0) node.replaceChildren(noScene(failure));
    },
  );
  const mark = (shown: Shown | null): void => {
    now = hold(shown);
    press();
  };
  return { id: "scenes", icon: SPARKLES, label: t("panel.tab.scenes"), node, show: mark };
}
