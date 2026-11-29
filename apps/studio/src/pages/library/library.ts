import "./library.css";
import { type Context, MUSIC, effectRow, sceneRow, trackRow } from "./rows.ts";
import { type Key, explain, t } from "../../core/i18n.ts";
import { type Library, library } from "../../core/library.ts";
import { type Room, rooms } from "../../core/api.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { importButton } from "./import.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { title } from "../../components/title/title.ts";

const SEGMENTS = ["all", "tracks", "scenes", "effects"] as const;
type Segment = (typeof SEGMENTS)[number];

const LABELS: Record<Segment, Key> = {
  all: "library.all",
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
  input.checked = value === segment;
  input.addEventListener("change", () => {
    segment = value;
    change();
  });
  label.append(input, t(LABELS[value]));
  return label;
}

function segments(change: () => void): HTMLElement {
  const group = element("div", "seg");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", t("nav.library"));
  group.append(...SEGMENTS.map((value) => option(value, change)));
  return group;
}

function section(heading: Key, rows: HTMLLIElement[], titled: boolean): HTMLElement[] {
  const list = element("ul", "library-list");
  if (rows.length === 0) list.append(element("li", "library-none", t("library.none")));
  else list.append(...rows);
  return titled ? [element("h2", "library-heading", t(heading)), list] : [list];
}

function content(data: Library, context: Context): HTMLElement[] {
  const all = segment === "all";
  const parts: HTMLElement[] = [];
  if (all || segment === "tracks") {
    parts.push(...section("library.tracks", data.tracks.map((track) => trackRow(track, context)), all));
  }
  if (all || segment === "scenes") {
    const rows = data.tracks.flatMap((track) => track.scenes.map((scene) => sceneRow(track, scene, context)));
    parts.push(...section("library.scenes", rows, all));
  }
  if ((all && data.effects.length > 0) || segment === "effects") {
    parts.push(...section("library.effects", data.effects.map((module) => effectRow(module, context)), all));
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

export function libraryPage(view: HTMLElement, signal: AbortSignal): void {
  const body = element("div", "library-body");
  let data: Library | null = null;
  let known: Room[] = [];
  const context: Context = {
    room: (id) => known.find((room) => room.id === id)?.name ?? id,
    reload: () => {
      load();
    },
  };
  const end = [segments(() => { draw(); }), importButton(context.reload)];
  const draw = (): void => {
    if (data === null) return;
    const blank = data.tracks.length === 0 && data.effects.length === 0;
    for (const node of end) node.hidden = blank;
    body.replaceChildren(...(blank ? [empty(context.reload)] : content(data, context)));
  };
  view.append(title({ text: t("nav.library"), end }), body);
  body.append(loading({ block: true }));
  // A newer read replaces an older one that answers late.
  let turn = 0;
  function load(): void {
    const mine = ++turn;
    Promise.all([library(), rooms().catch(() => known)]).then(
      ([next, list]) => {
        if (mine !== turn || signal.aborted) return;
        data = next;
        known = list;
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
    if (event.what === "library" || event.what === "rooms" || event.what === "all") load();
  });
  signal.addEventListener("abort", stop);
  load();
}
