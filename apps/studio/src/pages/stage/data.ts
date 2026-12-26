import { type Fixture, type Stage, fixtures, library, stages } from "../../core/stage.ts";
import { type Room, rooms } from "../../core/api.ts";
import { loadGrids } from "../../core/pads.ts";
import { alert } from "../../components/alert/alert.ts";
import type { IndexData } from "./index.ts";
import { element } from "../../core/dom.ts";
import { loading } from "../../components/loading/loading.ts";
import { empty as emptyBlock } from "../../components/empty/empty.ts";
import { PAGE_ICONS } from "../../components/icon/pages.ts";
import { NEW_ROOM, stageHref } from "../../core/stage-paths.ts";
import { partOfPath } from "../../core/router.ts";
import { t } from "../../core/i18n.ts";

export interface Data extends IndexData {
  fixtures: Fixture[];
}

async function read(): Promise<Data> {
  const [list, all, saved, shelf, grids] = await Promise.all([
    rooms(),
    fixtures(),
    stages(),
    library().catch((failure: unknown) => ({ failure })),
    loadGrids().catch((failure: unknown) => ({ failure })),
  ]);
  return { rooms: list, fixtures: all, stages: new Map(saved.map((s) => [s.room, s])), library: shelf, grids };
}

export const devicesOf = (room: Room, all: Fixture[]): Fixture[] =>
  room.devices.map((id) => all.find((d) => d.id === id) ?? { id, name: null, sku: null, family: null, category: null, length: null, chain: null });

export const stageOf = (data: Data, room: string): Stage => data.stages.get(room) ?? { room, size: [4, 3.5, 2.5], objects: [], lights: [] };

function empty(root: HTMLElement, head: HTMLElement): void {
  const add = element("a", "button primary", t("stage.add.room"));
  add.href = stageHref(NEW_ROOM);
  root.replaceChildren(head, emptyBlock({ icon: PAGE_ICONS.stage.d, title: t("stage.rooms.none"), body: t("stage.rooms.body"), actions: [add] }));
}

/** `head` holds the place of the title until `show` gives the page its own. */
export function boot(view: HTMLElement, signal: AbortSignal, head: HTMLElement, show: (root: HTMLElement, data: Data) => void): void {
  view.classList.add("stage-view");
  const root = element("div", "stage");
  root.append(head, loading({ block: true }));
  view.append(root);
  read()
    .then((data) => {
      if (signal.aborted) return;
      // A pad grid needs no room: with one, the list shows.
      const grids = "failure" in data.grids ? 0 : data.grids.length;
      if (data.rooms.length === 0 && grids === 0 && partOfPath("stage") !== NEW_ROOM) empty(root, head);
      else show(root, data);
    })
    .catch((error: unknown) => {
      if (!signal.aborted) root.replaceChildren(alert({ tone: "error", title: t("stage.failed"), failure: error }));
    });
}
