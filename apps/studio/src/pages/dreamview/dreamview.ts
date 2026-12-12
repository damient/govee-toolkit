// DreamView: the colors of the screen or of the sound, sent to the lights over `lan` while it runs.

import "./dreamview.css";
import { type Mode, type Status, settings } from "../../core/dreamview.ts";
import { type Permissions, type Sources, permissions, sources } from "../../core/dreamview-sources.ts";
import { type Room, devices, labelOf, rooms } from "../../core/api.ts";
import { type Frame, type Watch, current, follow, preview } from "../../core/dreamview-live.ts";
import { deniedLines, introduce, needs, sourceLines } from "./access.ts";
import { type Lamp, screenPanel } from "./screen.ts";
import { explain, t } from "../../core/i18n.ts";
import { type Reach, lightsSection, liveView, probe, showColors } from "./lights.ts";
import { model, setModel } from "./model.ts";
import { bandsView, musicSection, showBands } from "./music.ts";
import { alert } from "../../components/alert/alert.ts";
import { notice } from "../../components/notice/notice.ts";
import { MUSIC } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { failedToast, head } from "./head.ts";
import { loading } from "../../components/loading/loading.ts";
import { gridEditor, showScreen } from "./grid.ts";
import { roomSection } from "./room-fields.ts";
import { type Layouts, roomView } from "./room.ts";
import { fixtures, stages } from "../../core/stage.ts";
import { title } from "../../components/title/title.ts";

interface Found {
  sources: Sources;
  rooms: Room[];
  layouts: Layouts;
  lamps: Lamp[];
  /** The SKU of each light, by device ID. */
  skus: Map<string, string>;
  access: Permissions | null;
}

const NO_SOURCES: Sources = { displays: [], outputs: [], inputs: [], faults: {} };

/**
 * The lights that the grid can name: the lights of DreamView that have zones over `lan`. Without a status, every
 * light of the configuration.
 */
function lampsOf(status: Status | null, known: { id: string; name: string }[]): Lamp[] {
  const lights = status?.lights ?? [];
  if (lights.length === 0) return known;
  return lights
    .filter((light) => light.state !== "no_lan" && light.state !== "no_segments")
    .map((light) => ({ id: light.device, name: light.name }));
}

async function read(): Promise<Found> {
  const [next, found, list, known, access, layouts] = await Promise.all([
    settings(),
    sources().catch(() => NO_SOURCES),
    rooms().catch(() => []),
    devices().catch(() => []),
    permissions().catch(() => null),
    Promise.all([stages(), fixtures()]).then(
      ([found3d, all]): Layouts => ({ stages: found3d, fixtures: all }),
      (): Layouts => ({ stages: [], fixtures: [] }),
    ),
  ]);
  setModel(next);
  return {
    sources: found,
    rooms: list,
    layouts,
    lamps: lampsOf(
      current(),
      known.map((light) => ({ id: light.id, name: labelOf(light) })),
    ),
    access,
    skus: new Map(known.flatMap((light) => (light.sku === null ? [] : [[light.id, light.sku] as const]))),
  };
}

const running = (status: Status | null): boolean => status?.state === "on" || status?.state === "starting";

/** A scope that ends with `signal` or at the next call of `renew`. */
function scoped(signal: AbortSignal): () => AbortSignal {
  let controller: AbortController | null = null;
  return () => {
    controller?.abort();
    controller = new AbortController();
    return AbortSignal.any([signal, controller.signal]);
  };
}

/** What the left of the page shows: the bands, the grid or the room. The bands need a running DreamView. */
function visualOf(found: Found, on: boolean, signal: AbortSignal): HTMLElement[] {
  const chosen = model();
  if (chosen.mode === "music")
    return [on ? bandsView() : notice({ icon: MUSIC, title: t("dreamview.bands.idle"), tone: "dashed" })];
  if (chosen.screen.mapping === "grid") return [gridEditor(found.lamps)];
  const room = found.rooms.find((item) => item.id === chosen.room);
  return room === undefined ? [] : [roomView(room, found.layouts, signal)];
}

interface Parts {
  layout: HTMLElement;
  bar: HTMLElement;
  notes: HTMLElement;
  visual: HTMLElement;
  live: HTMLElement;
  panel: HTMLElement;
}

/** The view on the left, the settings and the lights in the panel on the right. */
function parts(): Parts {
  const notes = element("div", "dreamview-notes");
  const visual = element("div", "dreamview-visual");
  const panel = element("aside", "dreamview-side");
  const main = element("div", "dreamview-main");
  const live = element("div", "dreamview-colors");
  main.append(notes, visual, live);
  const bar = element("div", "dreamview-bar");
  const column = element("div", "dreamview-column");
  column.append(bar, panel);
  const layout = element("div", "dreamview-layout");
  layout.append(main, column);
  return { layout, bar, notes, visual, live, panel };
}

function notesOf(found: Found, mode: Mode): HTMLElement[] {
  const denied = found.access === null ? [] : deniedLines(found.access, needs(mode, model()));
  return denied.length > 0 ? denied : sourceLines(found.sources, found.access, mode, model());
}

function paintFrame(frame: Frame): void {
  showColors(frame.lights);
  showBands(frame.bands);
  showScreen(frame.screen);
}

function draw(view: HTMLElement, found: Found, signal: AbortSignal): void {
  const { layout, bar, notes, visual, live: colors, panel } = parts();
  let settingsNodes: HTMLElement[] = [];
  let lightsNode: HTMLElement = element("div", "");
  panel.append(lightsNode);
  let on = running(current());
  let lastState: Status["state"] | null = current()?.state ?? null;
  const renewVisual = scoped(signal);
  const watching = (): Watch[] => (on ? [model().mode === "music" ? "audio" : "screen"] : []);
  const showVisual = (): void => {
    showScreen(null);
    visual.replaceChildren(...visualOf(found, on, renewVisual()));
  };
  const showNotes = (mode: Mode): void => {
    notes.replaceChildren(...notesOf(found, mode));
  };
  const stream = preview(watching(), (frame) => {
    if (on) paintFrame(frame);
  }, signal);
  let heading: HTMLElement | null = null;
  const showMode = (mode: Mode): void => {
    const name = heading?.querySelector("h1")?.lastChild;
    if (name) name.textContent = t(mode === "music" ? "dreamview.title.music" : "dreamview.title.screen");
    for (const node of settingsNodes) node.remove();
    const before = model().room;
    const room = roomSection(found.rooms, () => {
      showMode(model().mode);
      top.again();
    });
    settingsNodes = [
      room,
      ...(mode === "music"
        ? musicSection(found.sources)
        : screenPanel(found.sources, found.rooms, found.layouts, () => {
            showMode(model().mode);
            if (model().room !== before) top.again();
          })),
    ];
    lightsNode.before(...settingsNodes);
    showVisual();
    showNotes(mode);
    stream.watch(watching());
  };
  const top = head(showMode);
  heading = title({ text: "", page: "dreamview" });
  bar.append(...top.nodes);
  const reach: Reach = new Map();
  let shownStatus: Status | null = null;
  const showLights = (): void => {
    const lights = shownStatus?.lights ?? [];
    const live = shownStatus?.state === "on";
    const next = lightsSection(lights, live, found.skus, reach);
    lightsNode.replaceWith(next);
    lightsNode = next;
    colors.replaceChildren(...(live ? [liveView(lights, found.skus)] : []));
  };
  const showStatus = (status: Status | null): void => {
    top.show(status);
    const was = on;
    on = running(status);
    shownStatus = status;
    showLights();
    if (status?.state === "off") probe(status.lights, reach, signal, showLights);
    if (on !== was) {
      stream.watch(watching());
      if (model().mode === "music") showVisual();
      else showScreen(null);
    }
    // A start that fails at once gives its toast in head.ts. This one is for a run that fails later.
    if (status?.state === "failed" && (lastState === "on" || lastState === "starting")) failedToast(status);
    lastState = status?.state ?? null;
  };
  view.append(heading, layout);
  // The source decides the permission that Music needs.
  panel.addEventListener("source", () => {
    showNotes(model().mode);
  });
  showStatus(current());
  showMode(model().mode);
  const stop = follow(showStatus);
  signal.addEventListener("abort", stop);
}

async function load(): Promise<Found> {
  await introduce();
  return read();
}

export function dreamviewPage(view: HTMLElement, signal: AbortSignal): void {
  const wait = loading();
  view.append(wait);
  load().then(
    (found) => {
      if (signal.aborted) return;
      wait.remove();
      draw(view, found, signal);
    },
    (failure: unknown) => {
      if (signal.aborted) return;
      wait.replaceWith(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
}
