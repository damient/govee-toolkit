// DreamView: the colors of the screen or of the sound, sent to the lights over `lan` while it runs.

import "./dreamview.css";
import { type Mode, type Status, settings } from "../../core/dreamview.ts";
import { type Permissions, type Sources, permissions, sources } from "../../core/dreamview-sources.ts";
import { type Room, devices, labelOf, rooms } from "../../core/api.ts";
import { current, follow, preview } from "../../core/dreamview-live.ts";
import { deniedLines, introduce, needs } from "./access.ts";
import { type Lamp, screenSection } from "./screen.ts";
import { explain, t } from "../../core/i18n.ts";
import { lightsSection, showColors } from "./lights.ts";
import { model, setModel } from "./model.ts";
import { musicSection, showBands } from "./music.ts";
import { alert } from "../../components/alert/alert.ts";
import { element } from "../../core/dom.ts";
import { failedToast, head } from "./head.ts";
import { loading } from "../../components/loading/loading.ts";
import { showScreen } from "./grid.ts";
import { title } from "../../components/title/title.ts";

interface Found {
  sources: Sources;
  rooms: Room[];
  lamps: Lamp[];
  access: Permissions | null;
}

const NO_SOURCES: Sources = { displays: [], outputs: [], inputs: [], faults: {} };

/** The lights that the grid can name: the lights of DreamView, then the other lights of the configuration. */
function lampsOf(status: Status | null, known: { id: string; name: string }[]): Lamp[] {
  const lamps: Lamp[] = (status?.lights ?? []).map((light) => ({ id: light.device, name: light.name }));
  for (const light of known) if (!lamps.some((lamp) => lamp.id === light.id)) lamps.push(light);
  return lamps;
}

async function read(): Promise<Found> {
  const [next, found, list, known, access] = await Promise.all([
    settings(),
    sources().catch(() => NO_SOURCES),
    rooms().catch(() => []),
    devices().catch(() => []),
    permissions().catch(() => null),
  ]);
  setModel(next);
  return {
    sources: found,
    rooms: list,
    lamps: lampsOf(
      current(),
      known.map((light) => ({ id: light.id, name: labelOf(light) })),
    ),
    access,
  };
}

function draw(view: HTMLElement, found: Found, signal: AbortSignal): void {
  const notes = element("div", "dreamview-notes");
  const lights = element("div", "");
  const body = element("div", "");
  let lastState: Status["state"] | null = current()?.state ?? null;
  const showNotes = (mode: Mode): void => {
    notes.replaceChildren(...(found.access === null ? [] : deniedLines(found.access, needs(mode, model()))));
  };
  const showMode = (mode: Mode): void => {
    body.replaceChildren(
      mode === "music" ? musicSection(found.sources) : screenSection(found.sources, found.rooms, found.lamps),
    );
    showNotes(mode);
    stream.watch(mode === "music" ? ["audio"] : ["screen"]);
  };
  const stream = preview(
    model().mode === "music" ? ["audio"] : ["screen"],
    (frame) => {
      showColors(frame.lights);
      showBands(frame.bands);
      showScreen(frame.screen);
    },
    signal,
  );
  const top = head(showMode);
  const showStatus = (status: Status | null): void => {
    top.show(status);
    lights.replaceChildren(lightsSection(status?.lights ?? []));
    // A start that fails at once gives its toast in head.ts. This one is for a run that fails later.
    if (status?.state === "failed" && (lastState === "on" || lastState === "starting")) failedToast(status);
    lastState = status?.state ?? null;
  };
  view.append(title({ text: t("dreamview.title"), page: "dreamview", end: top.nodes }), notes, lights, body);
  // The source decides the permission that Music needs.
  body.addEventListener("source", () => {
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
