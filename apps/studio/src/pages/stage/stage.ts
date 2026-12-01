import "./stage.css";
import { type Fixture, type Stage, fixtures, library, player, stages } from "../../core/stage.ts";
import { type IndexData, stageIndex } from "./index.ts";
import { pickOfQuery, roomOfPath, sceneHref, stageHref } from "./paths.ts";
import { type Room, rooms } from "../../core/api.ts";
import { type Pick } from "./scene/list.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { faultButton } from "./scene/faults.ts";
import { go } from "../../core/router.ts";
import { CHECK } from "../../components/icon/icon.ts";
import { follow, lightsOn, toggleLights } from "./output.ts";
import { menu } from "../../components/menu/menu.ts";
import { layout } from "./layout/layout.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { sceneMode } from "./scene/scene.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";
import { importButton } from "../library/import.ts";

type Mode = "layout" | "scene";

const ROOMS_ICON = "M4 4h16v16H4zM4 12h8M12 4v16";

/** What the page keeps while Studio stays open: the mode, and the last scene of each room. */
const memory: { mode: Mode; picks: Map<string, Pick> } = { mode: "layout", picks: new Map() };

interface Data extends IndexData {
  fixtures: Fixture[];
}

/** Write the open scene in the address, while the page shows `room`. */
function address(room: string, pick: Pick | null): void {
  const path = pick ? sceneHref(room, pick) : stageHref(room);
  if (roomOfPath() === room && location.pathname + location.search !== path) history.replaceState(null, "", path);
}

const devicesOf = (room: Room, all: Fixture[]): Fixture[] =>
  room.devices.map((id) => all.find((d) => d.id === id) ?? { id, name: null, sku: null, family: null, category: null, length: null });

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

function options(): HTMLElement {
  player().then(follow).catch(() => null);
  return menu({
    label: t("stage.options"),
    items: [{ text: t("stage.output.lights"), icon: CHECK, checked: lightsOn, run: toggleLights }],
  });
}

function draw(root: HTMLElement, data: Data, room: Room, signal: AbortSignal): void {
  let shown = new AbortController();
  signal.addEventListener("abort", () => {
    shown.abort();
  });
  const body = element("div", "stage-body");
  const faults = faultButton("failure" in data.library ? null : data.library);
  const render = (): void => {
    shown.abort();
    shown = new AbortController();
    body.replaceChildren();
    const stage = data.stages.get(room.id) ?? blank(room.id);
    const devices = devicesOf(room, data.fixtures);
    if (memory.mode === "layout") {
      address(room.id, null);
      player()
        .then((state) => {
          faults.update(state.faults);
        })
        .catch(() => null);
      layout(body, stage, devices, shown.signal, (saved) => {
        data.stages.set(saved.room, saved);
      });
    } else if ("failure" in data.library) {
      body.append(alert({ tone: "error", title: t("stage.library.failed"), failure: data.library.failure }));
    } else {
      const ctx = { stage, devices, library: data.library, pick: memory.picks.get(room.id) ?? null };
      sceneMode(body, { ...ctx, faults: faults.update, opened: (pick) => {
        if (pick) memory.picks.set(room.id, pick);
        address(room.id, pick);
      } }, shown.signal);
    }
  };
  const head = title({
    text: room.name,
    back: "/stage",
    end: [
      faults.root,
      modeSwitch(memory.mode, (mode) => {
        memory.mode = mode;
        render();
      }),
      options(),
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

/** One stage. A query with `track` and `scene` opens that scene. */
function showRoom(root: HTMLElement, data: Data, id: string, signal: AbortSignal): void {
  const room = data.rooms.find((item) => item.id === id);
  if (!room) {
    go("/stage", true);
    return;
  }
  const pick = pickOfQuery();
  if (pick) {
    memory.mode = "scene";
    memory.picks.set(room.id, pick);
  }
  draw(root, data, room, signal);
}

/** The Stage page: the list of the stages and the scenes at `/stage`, and one stage at `/stage/<room>`. */
export function stagePage(view: HTMLElement, signal: AbortSignal): void {
  view.classList.add("stage-view");
  const root = element("div", "stage");
  root.append(loading({ block: true }));
  view.append(root);
  const room = roomOfPath();
  read()
    .then((data) => {
      if (signal.aborted) return;
      if (data.rooms.length === 0) empty(root);
      else if (room === null) {
        const { group, body } = stageIndex(data, signal);
        root.replaceChildren(title({ text: t("nav.stage"), end: [group, importButton(() => {}, false)] }), body);
      }
      else showRoom(root, data, room, signal);
    })
    .catch((error: unknown) => {
      if (!signal.aborted) root.replaceChildren(alert({ tone: "error", title: t("stage.failed"), failure: error }));
    });
}
