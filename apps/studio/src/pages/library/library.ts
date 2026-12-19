import { PAGE_ICONS } from "../../components/icon/pages.ts";
import { reloader } from "../../core/reload.ts";
import "./library.css";
import { type Context, presetCard, trackCard } from "./cards.ts";
import { type BasicScene, loadBasicScenes } from "../../core/basic-scenes.ts";
import { basicSceneCard } from "./basic-card.ts";
import { type Section, type ShelfSpec, shelf } from "./shelf.ts";
import { explain, t } from "../../core/i18n.ts";
import { type Library, sharedLibrary } from "../../core/library.ts";
import { type Preset, loadPresets, presets } from "../../core/presets.ts";
import { type Found, type Room, devices, labelOf, rooms } from "../../core/api.ts";
import { keepRoom, pickedRoom, roomSelect } from "./room-select.ts";
import { element } from "../../core/dom.ts";
import { alert } from "../../components/alert/alert.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";
import { empty as emptyBlock } from "../../components/empty/empty.ts";
import { title } from "../../components/title/title.ts";

type Segment = "scenes" | "presets" | "tracks";

const SPEC: Omit<ShelfSpec<Segment>, "label"> = {
  order: ["scenes", "tracks", "presets"],
  labels: { all: "library.all", scenes: "library.scenes", tracks: "library.tracks", presets: "library.presets" },
  memory: { segment: "all" },
};

export function resetLibrary(): void {
  SPEC.memory.segment = "all";
}

type Data = Library & { presets: readonly Preset[]; basic: BasicScene[] };

/** `room` keeps the scenes of that room. The tracks and the presets belong to no room. */
function content(data: Data, context: Context, room: string | null): Section<Segment>[] {
  const basic = data.basic.filter((scene) => room === null || scene.room === room);
  const scenes: Section<Segment> = { segment: "scenes", cards: basic.map((scene) => basicSceneCard(scene, context)) };
  if (room !== null && SPEC.memory.segment !== "tracks" && SPEC.memory.segment !== "presets") return [scenes];
  return [
    scenes,
    { segment: "tracks", cards: data.tracks.map((track) => trackCard(track, context)) },
    { segment: "presets", cards: data.presets.map((preset) => presetCard(preset, context)), optional: true },
  ];
}

function empty(): HTMLElement {
  return emptyBlock({ icon: PAGE_ICONS.library.d, title: t("library.empty.title"), body: t("library.empty.body") });
}

interface Names {
  lights: Found[];
  rooms: Room[];
}

function contextOf(names: Names, reload: () => void): Context {
  return {
    light: (id) => {
      const found = names.lights.find((light) => light.id === id);
      return found === undefined ? id : labelOf(found);
    },
    reload,
  };
}

/** A failed read of the scenes, the lights or the rooms keeps the last list. */
const readAll = (data: Data | null, names: Names) =>
  Promise.all([
    sharedLibrary(),
    loadPresets().then(presets, presets),
    loadBasicScenes().catch(() => data?.basic ?? []),
    devices().catch(() => names.lights),
    rooms().catch(() => names.rooms),
  ]);

/** The room filter shows when there is a room, on a segment that holds the scenes. */
const filterHidden = (names: Names): boolean => names.rooms.length === 0 || ["tracks", "presets"].includes(SPEC.memory.segment);

export function libraryPage(view: HTMLElement, signal: AbortSignal): void {
  let data: Data | null = null;
  let room: string | null = null;
  const names: Names = { lights: [], rooms: [] };
  const context = contextOf(names, () => {
    load();
  });
  const holder = element("span", "library-room");
  const changed = (): void => void (holder.hidden = filterHidden(names));
  const { group, body, draw: show } = shelf({ ...SPEC, label: t("nav.library"), changed }, signal);
  const draw = (): void => {
    if (data === null) return;
    holder.replaceChildren(
      roomSelect(names.rooms, room, (next) => {
        room = next;
        keepRoom(room);
        draw();
      }),
    );
    const blank = [data.tracks, data.presets, data.basic].every((list) => list.length === 0);
    group.hidden = blank;
    holder.hidden = blank || filterHidden(names);
    if (blank) body.replaceChildren(empty());
    else show(content(data, context, room));
  };
  view.append(title({ text: t("nav.library"), page: "library", end: [holder, group] }), body);
  body.append(loading({ block: true }));
  const load = reloader(
    () => readAll(data, names),
    signal,
    ([next, kept, basic, found, list]) => {
      data = { ...next, presets: kept, basic };
      names.lights = found;
      names.rooms = list;
      room = pickedRoom(list);
      keepRoom(room);
      draw();
    },
    (failure) => {
      body.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
  const stop = listen((event) => {
    if (event.kind !== "changed") return;
    if (["library", "presets", "basic-scenes", "devices", "rooms", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}
