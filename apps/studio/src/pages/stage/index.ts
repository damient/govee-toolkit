// The first view of Stage: the stage of each room, every scene of the Library, and the effect modules.

import "../library/library.css";
import "./index.css";
import { type Effects, watchEffects } from "./effects.ts";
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
import { renameRoom, renameScene } from "./rename.ts";
import { seededArt } from "../../components/scene-art/scene-art.ts";
import { t } from "../../core/i18n.ts";

const STAGE = "M4 4h16v16H4zM4 15l5-4 4 3 3-2 4 3";
const COPY = "M8 8h11v11H8zM5 15H4V4h11v1";
const SCENE = "M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM4 9h16M8 4v5M16 4v5";

export interface IndexData {
  rooms: Room[];
  stages: Map<string, Stage>;
  /** The error in place of the library, for a server that has none. */
  library: Library | { failure: unknown };
}

type Segment = "stages" | "scenes" | "effects";

const SPEC: Omit<ShelfSpec<Segment>, "label"> = {
  order: ["stages", "scenes", "effects"],
  labels: { all: "library.all", stages: "stage.stages", scenes: "stage.scenes", effects: "library.effects" },
  memory: { segment: "all" },
};

/** The menu of a room card: Rename. */
function roomMenu(room: Room, all: Room[]): HTMLElement {
  const rename = async (): Promise<void> => {
    if (await renameRoom(room, all)) reload();
  };
  return actions(room.name, { text: t("stage.rename"), icon: EDIT, run: () => void rename() });
}

function stageCards(data: IndexData): HTMLLIElement[] {
  return data.rooms.map((room) => linkCard(STAGE, room.name, "", stageHref(room.id), undefined, roomMenu(room, data.rooms)));
}

/** Draw the page again, with what the server holds now. */
const reload = (): void => {
  go(location.pathname + location.search, true);
};

async function copy(track: string | null, from: string, name: string): Promise<void> {
  try {
    await createScene(track, { from });
    reload();
  } catch (error) {
    faultToast(error, name);
  }
}

async function favor(track: string | null, scene: SceneRef): Promise<void> {
  try {
    await setStageFavorite(track, scene.id, !scene.favorite);
    reload();
  } catch (error) {
    faultToast(error, scene.name);
  }
}

/** The menu of a scene card: Rename, Duplicate and Delete. */
function sceneMenu(track: string | null, scene: string, name: string): HTMLElement {
  const context = { light: (id: string) => id, reload };
  const rename = async (): Promise<void> => {
    if (await renameScene(track, scene, name)) reload();
  };
  return actions(
    name,
    { text: t("stage.rename"), icon: EDIT, run: () => void rename() },
    { text: t("stage.scene.copy"), icon: COPY, run: () => void copy(track, scene, name) },
    deleteItem(name, "stage.scene.delete.body", () => deleteScene(track, scene), context),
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
    node.append(starButton(scene.favorite, () => favor(track, scene)));
    return node;
  };
  const cards = [
    ...data.library.tracks.flatMap((track) => track.scenes.map((scene) => card(track.id, scene, track.title))),
    ...data.library.scenes.map((scene) => card(null, scene, t("stage.nomusic"))),
  ];
  return { segment: "scenes", cards, none: t("stage.index.scenes.none") };
}

/** The segments, for the title of the page, and the cards. */
export function stageIndex(data: IndexData, signal: AbortSignal): { group: HTMLElement; body: HTMLElement } {
  const { group, body, draw } = shelf({ ...SPEC, label: t("nav.stage") }, signal);
  const stages: Section<Segment> = { segment: "stages", cards: stageCards(data) };
  const scenes = sceneSection(data);
  // All leaves the effects out until they load.
  const show = (effects: Effects | null): void => {
    const cards = Array.isArray(effects) ? effects : [];
    const none = typeof effects === "string" ? effects : undefined;
    draw([stages, scenes, { segment: "effects", cards, optional: effects === null, ...(none === undefined ? {} : { none }) }]);
  };
  show(null);
  watchEffects(signal, show);
  body.classList.add("stage-index");
  return { group, body };
}
