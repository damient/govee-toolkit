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
import { type Found, devices, labelOf } from "../../core/api.ts";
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

/** The library shows All again. */
export function resetLibrary(): void {
  SPEC.memory.segment = "all";
}

type Data = Library & { presets: readonly Preset[]; basic: BasicScene[] };

function content(data: Data, context: Context): Section<Segment>[] {
  return [
    { segment: "scenes", cards: data.basic.map((scene) => basicSceneCard(scene, context)) },
    { segment: "tracks", cards: data.tracks.map((track) => trackCard(track, context)) },
    { segment: "presets", cards: data.presets.map((preset) => presetCard(preset, context)), optional: true },
  ];
}

function empty(): HTMLElement {
  return emptyBlock({ icon: PAGE_ICONS.library.d, title: t("library.empty.title"), body: t("library.empty.body") });
}

interface Names {
  lights: Found[];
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

export function libraryPage(view: HTMLElement, signal: AbortSignal): void {
  let data: Data | null = null;
  const names: Names = { lights: [] };
  const context = contextOf(names, () => {
    load();
  });
  const { group, body, draw: show } = shelf({ ...SPEC, label: t("nav.library") }, signal);
  const end = [group];
  const draw = (): void => {
    if (data === null) return;
    const blank = [data.tracks, data.presets, data.basic].every((list) => list.length === 0);
    for (const node of end) node.hidden = blank;
    if (blank) body.replaceChildren(empty());
    else show(content(data, context));
  };
  view.append(title({ text: t("nav.library"), page: "library", end }), body);
  body.append(loading({ block: true }));
  // The library shows without the presets and the scenes when they do not load.
  const read = () =>
    Promise.all([sharedLibrary(), loadPresets().then(presets, presets), loadBasicScenes().catch(() => data?.basic ?? []), devices().catch(() => names.lights)]);
  const load = reloader(
    read,
    signal,
    ([next, kept, basic, found]) => {
      data = { ...next, presets: kept, basic };
      names.lights = found;
      draw();
    },
    (failure) => {
      body.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
  const stop = listen((event) => {
    if (event.kind !== "changed") return;
    if (["library", "presets", "basic-scenes", "devices", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}
