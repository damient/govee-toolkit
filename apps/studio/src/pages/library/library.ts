import "./library.css";
import { type Context, MUSIC, effectCard, presetCard, trackCard } from "./cards.ts";
import { type BasicScene, loadBasicScenes } from "../../core/basic-scenes.ts";
import { basicSceneCard } from "./basic-card.ts";
import { type Fit, follow, grid } from "./grid.ts";
import { type Key, explain, t } from "../../core/i18n.ts";
import { type Library, type Track, library } from "../../core/library.ts";
import { type Preset, loadPresets, presets } from "../../core/presets.ts";
import { type Found, type Room, devices, labelOf, rooms } from "../../core/api.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { importButton } from "./import.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { title } from "../../components/title/title.ts";

const SEGMENTS = ["all", "presets", "scenes", "tracks", "effects"] as const;
type Segment = (typeof SEGMENTS)[number];

const LABELS: Record<Segment, Key> = {
  all: "library.all",
  presets: "library.presets",
  tracks: "library.tracks",
  scenes: "library.scenes",
  effects: "library.effects",
};

/** The segment stays while the user moves between pages. */
let segment: Segment = "all";

function option(value: Segment, change: () => void): HTMLLabelElement {
  const label = document.createElement("label");
  const input = document.createElement("input");
  input.type = "radio";
  input.name = "library-segment";
  input.value = value;
  input.checked = value === segment;
  input.addEventListener("change", () => {
    segment = value;
    change();
  });
  label.append(input, t(LABELS[value]));
  return label;
}

/** Check the radio of `to` and give it the focus. */
function select(group: HTMLElement, to: Segment): void {
  segment = to;
  const input = group.querySelector<HTMLInputElement>(`input[value="${to}"]`);
  if (input === null) return;
  input.checked = true;
  input.focus();
}

function segments(change: () => void): HTMLElement {
  const group = element("div", "seg");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", t("nav.library"));
  group.append(...SEGMENTS.map((value) => option(value, change)));
  return group;
}

/** What the page gives to the sections. */
interface Draw {
  context: Context;
  /** Open the segment of one category. */
  go: (to: Segment) => void;
  /** Collects the grids that follow the width. */
  fits: Fit[];
}

function section(to: Segment, cards: HTMLLIElement[], draw: Draw): HTMLElement[] {
  const all = segment === "all";
  const heading = LABELS[to];
  if (cards.length === 0) {
    const none = element("p", "library-none", t("library.none"));
    return all ? [element("h2", "library-heading", t(heading)), none] : [none];
  }
  if (!all) return [grid(cards)[0]];
  const more = { label: t("library.more", { count: String(cards.length) }), run: () => { draw.go(to); } };
  const [list, fit] = grid(cards, more);
  draw.fits.push(fit);
  return [element("h2", "library-heading", t(heading)), list];
}

/** What the page shows: the library, the presets and the basic scenes. */
type Shelf = Library & { presets: readonly Preset[]; scenes: BasicScene[] };

function content(data: Shelf, draw: Draw): HTMLElement[] {
  const all = segment === "all";
  const { context } = draw;
  const parts: HTMLElement[] = [];
  if ((all && data.presets.length > 0) || segment === "presets") {
    parts.push(...section("presets", data.presets.map((preset) => presetCard(preset, context)), draw));
  }
  if (all || segment === "scenes") {
    parts.push(...section("scenes", data.scenes.map((scene) => basicSceneCard(scene, context)), draw));
  }
  if (all || segment === "tracks") {
    parts.push(...section("tracks", data.tracks.map((track) => trackCard(track, context)), draw));
  }
  if ((all && data.effects.length > 0) || segment === "effects") {
    parts.push(...section("effects", data.effects.map((module) => effectCard(module, context)), draw));
  }
  return parts;
}

function empty(reload: () => void): HTMLElement {
  return notice({
    icon: MUSIC,
    title: t("library.empty.title"),
    body: t("library.empty.body"),
    tone: "ember",
    actions: [importButton(reload)],
  });
}

/** The rooms and the lights of the last read, which name the IDs of a card. */
interface Names {
  rooms: Room[];
  lights: Found[];
  tracks: Track[];
}

function contextOf(names: Names, reload: () => void): Context {
  return {
    room: (id) => names.rooms.find((room) => room.id === id)?.name ?? id,
    light: (id) => {
      const found = names.lights.find((light) => light.id === id);
      return found === undefined ? id : labelOf(found);
    },
    track: (id) => names.tracks.find((track) => track.id === id)?.title ?? null,
    reload,
  };
}

export function libraryPage(view: HTMLElement, signal: AbortSignal): void {
  const body = element("div", "library-body");
  let data: Shelf | null = null;
  const names: Names = { rooms: [], lights: [], tracks: [] };
  const context = contextOf(names, () => {
    load();
  });
  const group = segments(() => { draw(); });
  const end = [group, importButton(context.reload)];
  const fit = follow(body, signal);
  const go = (to: Segment): void => { select(group, to); draw(); view.scrollTo({ top: 0 }); };
  const draw = (): void => {
    if (data === null) return;
    const blank = [data.tracks, data.effects, data.presets, data.scenes].every((list) => list.length === 0);
    for (const node of end) node.hidden = blank;
    const fits: Fit[] = [];
    body.replaceChildren(...(blank ? [empty(context.reload)] : content(data, { context, go, fits })));
    fit(fits);
  };
  view.append(title({ text: t("nav.library"), end }), body);
  body.append(loading({ block: true }));
  // A newer read replaces an older one that answers late.
  let turn = 0;
  function load(): void {
    const mine = ++turn;
    // The library shows without the presets and the scenes when they do not load.
    const scenes = loadBasicScenes().catch(() => data?.scenes ?? []);
    const named = devices().catch(() => names.lights);
    Promise.all([library(), loadPresets().then(presets, presets), rooms().catch(() => names.rooms), scenes, named]).then(
      ([next, kept, list, basic, found]) => {
        if (mine !== turn || signal.aborted) return;
        data = { ...next, presets: kept, scenes: basic };
        Object.assign(names, { rooms: list, lights: found, tracks: next.tracks });
        draw();
      },
      (failure: unknown) => {
        if (mine !== turn || signal.aborted) return;
        // The list on the screen stays: the next event reads it again.
        if (data === null) body.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
      },
    );
  }
  const stop = listen((event) => {
    if (event.kind !== "changed") return;
    if (["library", "presets", "basic-scenes", "rooms", "devices", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}
