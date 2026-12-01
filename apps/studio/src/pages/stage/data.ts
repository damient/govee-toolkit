// What both pages of one stage read, and the parts of their titles.

import { type Fixture, type Stage, fixtures, library, player, stages } from "../../core/stage.ts";
import { type Room, rooms } from "../../core/api.ts";
import { CHECK } from "../../components/icon/icon.ts";
import { alert } from "../../components/alert/alert.ts";
import type { IndexData } from "./index.ts";
import { element } from "../../core/dom.ts";
import { follow, lightsOn, toggleLights } from "./output.ts";
import { loading } from "../../components/loading/loading.ts";
import { menu } from "../../components/menu/menu.ts";
import { notice } from "../../components/notice/notice.ts";
import { t } from "../../core/i18n.ts";

const ROOMS_ICON = "M4 4h16v16H4zM4 12h8M12 4v16";

export interface Data extends IndexData {
  fixtures: Fixture[];
}

async function read(): Promise<Data> {
  const [list, all, saved] = await Promise.all([rooms(), fixtures(), stages()]);
  const shelf = await library().catch((failure: unknown) => ({ failure }));
  return { rooms: list, fixtures: all, stages: new Map(saved.map((s) => [s.room, s])), library: shelf };
}

export const devicesOf = (room: Room, all: Fixture[]): Fixture[] =>
  room.devices.map((id) => all.find((d) => d.id === id) ?? { id, name: null, sku: null, family: null, category: null, length: null });

export const stageOf = (data: Data, room: string): Stage => data.stages.get(room) ?? { room, size: [4, 3.5, 2.5], objects: [], lights: [] };

export function options(): HTMLElement {
  player().then(follow).catch(() => null);
  return menu({
    label: t("stage.options"),
    items: [{ text: t("stage.output.lights"), icon: CHECK, checked: lightsOn, run: toggleLights }],
  });
}

/** The notice of a Studio with no room. */
function empty(root: HTMLElement): void {
  const setup = element("a", "button primary", t("stage.rooms.setup"));
  setup.href = "/setup/rooms";
  root.replaceChildren(notice({ icon: ROOMS_ICON, title: t("stage.rooms.none"), body: t("stage.rooms.body"), actions: [setup], level: "h1" }));
}

/** Read the data, and call `show` unless the server has no room. */
export function boot(view: HTMLElement, signal: AbortSignal, show: (root: HTMLElement, data: Data) => void): void {
  view.classList.add("stage-view");
  const root = element("div", "stage");
  root.append(loading({ block: true }));
  view.append(root);
  read()
    .then((data) => {
      if (signal.aborted) return;
      if (data.rooms.length === 0) empty(root);
      else show(root, data);
    })
    .catch((error: unknown) => {
      if (!signal.aborted) root.replaceChildren(alert({ tone: "error", title: t("stage.failed"), failure: error }));
    });
}
