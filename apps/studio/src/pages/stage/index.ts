// The first view of Stage: the stage of each room, every scene of the Library, and the effect modules.

import "./index.css";
import type { Library, Stage } from "../../core/stage.ts";
import { sceneHref, stageHref } from "./paths.ts";
import type { Room } from "../../core/api.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { icon } from "../../components/icon/icon.ts";
import { t } from "../../core/i18n.ts";
import { effectSection } from "./effects.ts";

const STAGE = "M4 4h16v16H4zM4 15l5-4 4 3 3-2 4 3";
const SCENE = "M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM4 9h16M8 4v5M16 4v5";

export interface IndexData {
  rooms: Room[];
  stages: Map<string, Stage>;
  /** The error in place of the library, for a server that has none. */
  library: Library | { failure: unknown };
}

function row(mark: string, href: string, name: string, meta: string): HTMLLIElement {
  const li = element("li", "");
  const link = element("a", "stage-index-row");
  link.href = href;
  const badge = element("span", "stage-index-mark");
  badge.append(icon(mark));
  const text = element("span", "stage-index-text");
  text.append(element("span", "stage-index-name", name), element("span", "stage-index-meta", meta));
  link.append(badge, text);
  li.append(link);
  return li;
}

function list(rows: HTMLLIElement[], none: string): HTMLUListElement {
  const node = element("ul", "stage-index-list");
  if (rows.length === 0) node.append(element("li", "stage-index-none", none));
  else node.append(...rows);
  return node;
}

function stageRows(data: IndexData): HTMLLIElement[] {
  return data.rooms.map((room) => {
    const placed = data.stages.get(room.id)?.lights.length ?? 0;
    const meta = t("stage.index.placed", { placed: String(placed), count: String(room.devices.length) });
    return row(STAGE, stageHref(room.id), room.name, meta);
  });
}

function sceneSection(data: IndexData): HTMLElement {
  if ("failure" in data.library) return alert({ tone: "error", title: t("stage.library.failed"), failure: data.library.failure });
  const name = (id: string): string => data.rooms.find((room) => room.id === id)?.name ?? id;
  const rows = data.library.tracks.flatMap((track) =>
    track.scenes.map((scene) =>
      row(SCENE, sceneHref(scene.room, { track: track.id, scene: scene.id }), scene.name, `${track.title} · ${name(scene.room)}`),
    ),
  );
  const none = data.library.tracks.length > 0 ? "stage.index.scenes.none" : "stage.scenes.notracks";
  return list(rows, t(none));
}

export function stageIndex(data: IndexData, signal: AbortSignal): HTMLElement {
  const body = element("div", "stage-index");
  body.append(
    element("h2", "stage-index-heading", t("stage.stages")),
    list(stageRows(data), ""),
    element("h2", "stage-index-heading", t("stage.scenes")),
    sceneSection(data),
    ...effectSection(signal),
  );
  return body;
}
