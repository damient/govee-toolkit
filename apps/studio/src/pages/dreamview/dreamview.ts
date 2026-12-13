// DreamView: the colors of the screen or of the sound, sent to the lights over `lan` while it runs.

import "./dreamview.css";
import { type Mode, type Status, settings } from "../../core/dreamview.ts";
import { type Permissions, type Sources, permissions, sources } from "../../core/dreamview-sources.ts";
import { type Room, devices, labelOf, rooms } from "../../core/api.ts";
import { type Frame, type Watch, current, follow, preview, running } from "../../core/dreamview-live.ts";
import { deniedLines, introduce, needs, sourceLines } from "./access.ts";
import { type Lamp, screenPanel } from "./screen.ts";
import { explain, t } from "../../core/i18n.ts";
import { type Reach, lightsSection, liveView, probe, showColors } from "./lights.ts";
import { model, setModel } from "./model.ts";
import { chosen as isChosen, pickable } from "./pick.ts";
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
import { type LitRoom, litRoom } from "./room-live.ts";
import { fixtures, stages } from "../../core/stage.ts";
import { setupFirst } from "../setup/first.ts";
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
 * The lights that the grid can name: the lights that DreamView can send colors to. Without a status, every light of
 * the configuration. The grid shows the chosen ones.
 */
function lampsOf(status: Status | null, known: { id: string; name: string }[]): Lamp[] {
  const lights = status?.lights ?? [];
  if (lights.length === 0) return known;
  return lights.filter((light) => pickable(light)).map((light) => ({ id: light.device, name: light.name }));
}

async function read(known: Awaited<ReturnType<typeof devices>>): Promise<Found> {
  const [next, found, list, access, layouts] = await Promise.all([
    settings(),
    sources().catch(() => NO_SOURCES),
    rooms().catch(() => []),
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

/** A scope that ends with `signal` or at the next call of `renew`. */
function scoped(signal: AbortSignal): () => AbortSignal {
  let controller: AbortController | null = null;
  return () => {
    controller?.abort();
    controller = new AbortController();
    return AbortSignal.any([signal, controller.signal]);
  };
}

/** The 3D room of the room mapping of Music, which the preview lights. */
let lit: LitRoom | null = null;

/** What the left of the page shows: the bands, the grid or the room. The bands need a running DreamView. The room mapping of Music shows the room without its screen. While Live runs, the preview lights the room, and the bands go under it. */
function visualOf(found: Found, on: boolean, signal: AbortSignal): HTMLElement[] {
  const chosen = model();
  const room = found.rooms.find((item) => item.id === chosen.room);
  lit = null;
  if (chosen.mode === "music") {
    if (chosen.music.mapping !== "room")
      return [on ? bandsView() : notice({ icon: MUSIC, title: t("dreamview.bands.idle"), tone: "dashed" })];
    if (room === undefined) return on ? [bandsView()] : [];
    if (!on) return [roomView(room, found.layouts, signal, false)];
    lit = litRoom(room, found.layouts, signal);
    return [lit.node, bandsView()];
  }
  if (chosen.screen.mapping === "grid") return [gridEditor(found.lamps.filter((lamp) => isChosen(lamp.id)), signal)];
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
  lit?.show(frame.lights);
  showBands(frame.bands);
  showScreen(frame.screen);
}

/** The Lights block of the panel and the live colors of the lights. */
function lightsView(panel: HTMLElement, colors: HTMLElement, found: Found, signal: AbortSignal, picked: () => void) {
  let node: HTMLElement = element("div", "");
  panel.append(node);
  const reach: Reach = new Map();
  let shown: Status | null = null;
  const show = (): void => {
    const lights = shown?.lights ?? [];
    const live = shown?.state === "on";
    const next = lightsSection(lights, live, found.skus, reach, () => {
      show();
      picked();
    });
    node.replaceWith(next);
    node = next;
    colors.replaceChildren(...(live ? [liveView(lights, found.skus)] : []));
  };
  return {
    anchor: (): HTMLElement => node,
    update(status: Status | null): void {
      shown = status;
      show();
      if (status?.state === "off") probe(status.lights, reach, signal, show);
    },
  };
}

/** The settings of a mode, before the Lights block. `again` reads the head again after a change of room. */
function settingsView(
  found: Found,
  anchor: () => HTMLElement,
  again: () => void,
  after: (mode: Mode) => void,
): (mode: Mode) => void {
  let nodes: HTMLElement[] = [];
  const show = (mode: Mode): void => {
    for (const node of nodes) node.remove();
    const before = model().room;
    const mapped = (): void => {
      show(model().mode);
      if (model().room !== before) again();
    };
    const room = roomSection(found.rooms, () => {
      show(model().mode);
      again();
    });
    nodes = [
      room,
      ...(mode === "music"
        ? musicSection(found.sources, found.rooms, mapped)
        : screenPanel(found.sources, found.rooms, found.layouts, mapped)),
    ];
    anchor().before(...nodes);
    after(mode);
  };
  return show;
}

function draw(view: HTMLElement, found: Found, signal: AbortSignal): void {
  const { layout, bar, notes, visual, live: colors, panel } = parts();
  const lights = lightsView(panel, colors, found, signal, () => { showVisual(); });
  let on = running(current());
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
  const heading = title({ text: t("nav.live"), page: "live" });
  const showMode = settingsView(found, lights.anchor, () => { top.again(); }, (mode) => {
    showVisual();
    showNotes(mode);
    stream.watch(watching());
  });
  const top = head(showMode);
  bar.append(...top.nodes);
  const showStatus = (status: Status | null): void => {
    top.show(status);
    const was = on;
    on = running(status);
    lights.update(status);
    if (on !== was) {
      stream.watch(watching());
      if (model().mode === "music") showVisual();
      else showScreen(null);
    }
    // A start that fails at once gives its toast in head.ts. This one is for a run that fails later.
    if (status?.state === "failed" && was) failedToast(status);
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

/** `null` while the server knows no light: the page then asks for no permission. */
async function load(): Promise<Found | null> {
  const known = await devices();
  if (known.length === 0) return null;
  await introduce();
  return read(known);
}

export function dreamviewPage(view: HTMLElement, signal: AbortSignal): void {
  const wait = loading();
  view.append(wait);
  load().then(
    (found) => {
      if (signal.aborted) return;
      if (found === null) wait.replaceWith(title({ text: t("nav.live"), page: "live" }), setupFirst("dreamview.empty.body"));
      else {
        wait.remove();
        draw(view, found, signal);
      }
    },
    (failure: unknown) => {
      if (signal.aborted) return;
      wait.replaceWith(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
}
