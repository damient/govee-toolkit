import "./library.css";
import { type Context, MUSIC, presetCard, trackCard } from "./cards.ts";
import { type BasicScene, loadBasicScenes } from "../../core/basic-scenes.ts";
import { basicSceneCard } from "./basic-card.ts";
import { type Section, type ShelfSpec, shelf } from "./shelf.ts";
import { explain, t } from "../../core/i18n.ts";
import { type Library, library } from "../../core/library.ts";
import { type Preset, loadPresets, presets } from "../../core/presets.ts";
import { type Found, devices, labelOf } from "../../core/api.ts";
import { alert } from "../../components/alert/alert.ts";
import { importButton } from "./import.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { title } from "../../components/title/title.ts";

type Segment = "scenes" | "presets" | "tracks";

const SPEC: Omit<ShelfSpec<Segment>, "label"> = {
  order: ["scenes", "tracks", "presets"],
  labels: { all: "library.all", scenes: "library.scenes", tracks: "library.tracks", presets: "library.presets" },
  memory: { segment: "all" },
};

/** What the page shows: the library, the presets and the basic scenes. */
type Data = Library & { presets: readonly Preset[]; scenes: BasicScene[] };

function content(data: Data, context: Context): Section<Segment>[] {
  return [
    { segment: "scenes", cards: data.scenes.map((scene) => basicSceneCard(scene, context)) },
    { segment: "tracks", cards: data.tracks.map((track) => trackCard(track, context)) },
    { segment: "presets", cards: data.presets.map((preset) => presetCard(preset, context)), optional: true },
  ];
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

/** The lights of the last read, which name the IDs of a card. */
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
  const end = [group, importButton(context.reload)];
  const draw = (): void => {
    if (data === null) return;
    const blank = [data.tracks, data.presets, data.scenes].every((list) => list.length === 0);
    for (const node of end) node.hidden = blank;
    if (blank) body.replaceChildren(empty(context.reload));
    else show(content(data, context));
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
    Promise.all([library(), loadPresets().then(presets, presets), scenes, named]).then(
      ([next, kept, basic, found]) => {
        if (mine !== turn || signal.aborted) return;
        data = { ...next, presets: kept, scenes: basic };
        names.lights = found;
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
    if (["library", "presets", "basic-scenes", "devices", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}
