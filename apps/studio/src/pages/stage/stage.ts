import "./stage.css";
import { type Fixture, type Library, type Stage, fixtures, library, stages } from "../../core/stage.ts";
import { type Room, rooms } from "../../core/api.ts";
import { type Pick } from "./scene/list.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { layout } from "./layout/layout.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { sceneMode } from "./scene/scene.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";

type Mode = "layout" | "scene";

const ROOMS_ICON = "M4 4h16v16H4zM4 12h8M12 4v16";

/** What the page keeps while Studio stays open. */
const memory: { room: string | null; mode: Mode; picks: Map<string, Pick> } = { room: null, mode: "layout", picks: new Map() };

interface Data {
  rooms: Room[];
  fixtures: Fixture[];
  stages: Map<string, Stage>;
  /** The error in place of the library, for a server that has none. */
  library: Library | { failure: unknown };
}

/** The pick of the address: `/stage?track=..&scene=..`, as the Library links it. */
function linked(): Pick | null {
  const query = new URLSearchParams(location.search);
  const [track, scene] = [query.get("track"), query.get("scene")];
  return track !== null && scene !== null ? { track, scene } : null;
}

function address(pick: Pick | null): void {
  const query = pick ? `?${new URLSearchParams({ track: pick.track, scene: pick.scene }).toString()}` : "";
  if (location.pathname === "/stage" && location.search !== query) history.replaceState(null, "", `/stage${query}`);
}

const devicesOf = (room: Room, all: Fixture[]): Fixture[] =>
  room.devices.map((id) => all.find((d) => d.id === id) ?? { id, name: null, sku: null, family: null, length: null });

const blank = (room: string): Stage => ({ room, size: [4, 3.5, 2.5], objects: [], lights: [] });

function modeSwitch(mode: Mode, change: (mode: Mode) => void): HTMLElement {
  const seg = element("div", "seg");
  seg.setAttribute("role", "radiogroup");
  seg.setAttribute("aria-label", t("stage.mode"));
  for (const value of ["layout", "scene"] as const) {
    const label = element("label", "");
    const input = element("input", "");
    input.type = "radio";
    input.name = "stage-mode";
    input.checked = value === mode;
    input.addEventListener("change", () => {
      change(value);
    });
    label.append(input, t(value === "layout" ? "stage.mode.layout" : "stage.mode.scene"));
    seg.append(label);
  }
  return seg;
}

function roomSelect(list: Room[], room: string, change: (room: string) => void): HTMLSelectElement {
  const node = element("select", "stage-room");
  node.setAttribute("aria-label", t("stage.room.pick"));
  for (const item of list) {
    const option = element("option", "", item.name);
    option.value = item.id;
    node.append(option);
  }
  node.value = room;
  node.addEventListener("change", () => {
    change(node.value);
  });
  return node;
}

function draw(root: HTMLElement, data: Data, signal: AbortSignal): void {
  let shown = new AbortController();
  signal.addEventListener("abort", () => {
    shown.abort();
  });
  const body = element("div", "stage-body");
  const render = (): void => {
    shown.abort();
    shown = new AbortController();
    body.replaceChildren();
    const room = data.rooms.find((item) => item.id === memory.room) ?? data.rooms[0];
    if (!room) return;
    const stage = data.stages.get(room.id) ?? blank(room.id);
    const devices = devicesOf(room, data.fixtures);
    if (memory.mode === "layout") {
      address(null);
      layout(body, stage, devices, shown.signal, (saved) => {
        data.stages.set(saved.room, saved);
      });
    } else if ("failure" in data.library) {
      body.append(alert({ tone: "error", title: t("stage.library.failed"), failure: data.library.failure }));
    } else {
      const ctx = { stage, devices, library: data.library, pick: memory.picks.get(room.id) ?? null };
      sceneMode(body, { ...ctx, opened: (pick) => {
        if (pick) memory.picks.set(room.id, pick);
        address(pick);
      } }, shown.signal);
    }
  };
  const head = title({
    text: t("nav.stage"),
    end: [
      roomSelect(data.rooms, memory.room ?? "", (id) => {
        memory.room = id;
        render();
      }),
      modeSwitch(memory.mode, (mode) => {
        memory.mode = mode;
        render();
      }),
    ],
  });
  root.replaceChildren(head, body);
  render();
}

function empty(root: HTMLElement): void {
  const setup = element("a", "button primary", t("stage.rooms.setup"));
  setup.href = "/setup/rooms";
  root.replaceChildren(notice({ icon: ROOMS_ICON, title: t("stage.rooms.none"), body: t("stage.rooms.body"), actions: [setup], level: "h1" }));
}

async function read(): Promise<Data> {
  const [list, all, saved] = await Promise.all([rooms(), fixtures(), stages()]);
  const shelf = await library().catch((failure: unknown) => ({ failure }));
  return { rooms: list, fixtures: all, stages: new Map(saved.map((s) => [s.room, s])), library: shelf };
}

/** The Stage page. A link with `track` and `scene` opens that scene, in the room that it targets. */
export function stagePage(view: HTMLElement, signal: AbortSignal): void {
  view.classList.add("stage-view");
  const root = element("div", "stage");
  root.append(loading({ block: true }));
  view.append(root);
  read()
    .then((data) => {
      if (signal.aborted) return;
      if (data.rooms.length === 0) {
        empty(root);
        return;
      }
      const pick = linked();
      const owner = pick && !("failure" in data.library) ? data.library.tracks.find((tr) => tr.id === pick.track)?.scenes.find((s) => s.id === pick.scene) : undefined;
      if (pick && owner) {
        memory.room = owner.room;
        memory.mode = "scene";
        memory.picks.set(owner.room, pick);
      }
      if (!data.rooms.some((room) => room.id === memory.room)) memory.room = data.rooms[0]?.id ?? null;
      draw(root, data, signal);
    })
    .catch((error: unknown) => {
      if (!signal.aborted) root.replaceChildren(alert({ tone: "error", title: t("stage.failed"), failure: error }));
    });
}
