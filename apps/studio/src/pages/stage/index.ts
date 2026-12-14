import "../library/library.css";
import "./index.css";
import { type Effects, watchEffects } from "./effects.ts";
import { type Pads, watchPads } from "./pads.ts";
import type { Grid } from "../../core/pads.ts";
import { type Library, type SceneRef, type Stage, createScene, deleteScene } from "../../core/stage.ts";
import { type Section, type ShelfSpec, shelf } from "../library/shelf.ts";
import { liveHref, stageHref } from "./paths.ts";
import type { Room } from "../../core/api.ts";
import { actions, deleteItem, linkCard, starButton } from "../library/cards.ts";
import { setStageFavorite } from "../../core/stage-favorites.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { go } from "../../core/router.ts";
import { markStageScene } from "../library/active.ts";
import { EDIT } from "../../components/icon/icon.ts";
import { renameScene } from "./rename.ts";
import { seededArt } from "../../components/scene-art/scene-art.ts";
import { t } from "../../core/i18n.ts";

export const ROOM = "M4 4h16v16H4zM4 15l5-4 4 3 3-2 4 3";
const COPY = "M8 8h11v11H8zM5 15H4V4h11v1";
export const SCENE = "M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM4 9h16M8 4v5M16 4v5";

export interface IndexData {
  rooms: Room[];
  stages: Map<string, Stage>;
  /** The error in place of the library, for a server that has none. */
  library: Library | { failure: unknown };
  grids: Grid[] | { failure: unknown };
}

type Segment = "stages" | "pads" | "scenes" | "effects";

const SPEC: Omit<ShelfSpec<Segment>, "label"> = {
  order: ["stages", "pads", "scenes", "effects"],
  labels: { all: "library.all", stages: "stage.stages", pads: "stage.pads", scenes: "stage.scenes", effects: "library.effects" },
  memory: { segment: "all" },
};

/** A click on Stage in the navigation, on the Stage page. */
export function resetStage(): void {
  SPEC.memory.segment = "all";
}

function stageCards(data: IndexData): HTMLLIElement[] {
  return data.rooms.map((room) => linkCard(ROOM, room.name, "", stageHref(room.id)));
}

const reload = (): void => {
  go(location.pathname + location.search, true);
};

/** Run `change`, then draw the page again. A failure shows a toast titled `name`. */
async function then(change: () => Promise<unknown>, name: string): Promise<void> {
  try {
    await change();
    reload();
  } catch (error) {
    faultToast(error, name);
  }
}

function sceneMenu(track: string | null, scene: string, name: string): HTMLElement {
  const context = { light: (id: string) => id, reload };
  const rename = async (): Promise<void> => {
    if (await renameScene(track, scene, name)) reload();
  };
  return actions(
    name,
    { text: t("stage.rename"), icon: EDIT, run: () => void rename() },
    { text: t("stage.scene.copy"), icon: COPY, run: () => void then(() => createScene(track, { from: scene }), name) },
    deleteItem(name, "stage.scene.delete.body", () => deleteScene(track, scene), context),
  );
}

/** Favorites first. In each group, the scene played last comes first, then a scene never played, by name. */
function byLastPlayed(a: SceneRef, b: SceneRef): number {
  return (
    Number(b.favorite) - Number(a.favorite) ||
    (b.played ?? -1) - (a.played ?? -1) ||
    a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" })
  );
}

function sceneSection(data: IndexData): Section<Segment> {
  if ("failure" in data.library) return { segment: "scenes", cards: [], none: t("stage.library.failed") };
  const name = (id: string): string => data.rooms.find((room) => room.id === id)?.name ?? id;
  const card = (track: string | null, scene: SceneRef, meta: string): HTMLLIElement => {
    const href = liveHref(scene.room, { track, scene: scene.id });
    const more = sceneMenu(track, scene.id, scene.name);
    const node = linkCard(seededArt((track ?? "") + scene.id), scene.name, `${meta} · ${name(scene.room)} · ${t(`stage.mode.${scene.mode}.short`)}`, href, SCENE, more);
    markStageScene(node, track, scene.id);
    node.append(starButton(scene.favorite, () => then(() => setStageFavorite(track, scene.id, !scene.favorite), scene.name)));
    return node;
  };
  const entries = [
    ...data.library.tracks.flatMap((track) => track.scenes.map((scene) => ({ track: track.id, scene, meta: track.title }))),
    ...data.library.scenes.map((scene) => ({ track: null, scene, meta: t("stage.nomusic") })),
  ];
  entries.sort((a, b) => byLastPlayed(a.scene, b.scene));
  const cards = entries.map((entry) => card(entry.track, entry.scene, entry.meta));
  return { segment: "scenes", cards, none: t("stage.index.scenes.none") };
}

export function stageIndex(data: IndexData, signal: AbortSignal): { group: HTMLElement; body: HTMLElement } {
  const { group, body, draw } = shelf({ ...SPEC, label: t("nav.stage") }, signal);
  const stages: Section<Segment> = { segment: "stages", cards: stageCards(data) };
  let scenes = sceneSection(data);
  let pads: Section<Segment> = { segment: "pads", cards: [] };
  let effect: Section<Segment> = { segment: "effects", cards: [] };
  const redraw = (): void => {
    draw([stages, pads, scenes, effect]);
  };
  watchPads(data.grids, signal, (read: Pads) => {
    pads = typeof read === "string" ? { segment: "pads", cards: [], none: read } : { segment: "pads", cards: read, none: t("stage.index.pads.none") };
    redraw();
  });
  // A change of the library from another window redraws the scenes, as on the Library page.
  watchEffects(data.library, signal, (effects: Effects, read: Library | null) => {
    if (read !== null) scenes = sceneSection({ ...data, library: read });
    effect = typeof effects === "string" ? { segment: "effects", cards: [], none: effects } : { segment: "effects", cards: effects };
    redraw();
  });
  body.classList.add("stage-index");
  return { group, body };
}
