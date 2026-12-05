import { type Found, devices, labelOf } from "../../core/api.ts";
import { added, provision, reachable } from "../../core/ble.ts";
import { alert } from "../../components/alert/alert.ts";
import { button } from "../../components/button/button.ts";
import { explain, t } from "../../core/i18n.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { go, pathOf } from "../../core/router.ts";
import { CHECK, REFRESH, WIFI } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { type Phase } from "./progress.ts";
import { type State, card, selectable } from "./card.ts";
import { allSwitch } from "./all.ts";

/** Give one light the saved network, then wait for it on `lan`. */
async function rejoin(state: State, light: Found, endpoint: string, draw: () => void): Promise<void> {
  const set = (phase: Phase): void => {
    state.phases.set(light.id, phase);
    draw();
  };
  set({ kind: "running", at: 0 });
  try {
    const result = await provision(endpoint, undefined, false);
    if (result.joined === "no") {
      set({ kind: "failed", at: 0, text: t("rejoin.refused") });
      toast({ tone: "error", title: labelOf(light), body: t("nearby.refused") });
      return;
    }
    set({ kind: "running", at: 1 });
    if (await reachable(light.id)) {
      set({ kind: "done" });
      return;
    }
    const manual = result.lan_control === "manual";
    set({ kind: "failed", at: 1, text: t(manual ? "rejoin.manual" : "rejoin.unreached") });
    toast({ tone: "warning", title: labelOf(light), body: t(manual ? "rejoin.manual.body" : "rejoin.unreached.body") });
  } catch (failure: unknown) {
    const phase = state.phases.get(light.id);
    set({ kind: "failed", at: phase?.kind === "running" ? phase.at : 0, text: t("rejoin.stopped") });
    faultToast(failure, labelOf(light));
  }
}

/** One light at a time: a `ble` link carries one setup. The queue stops when the view goes. */
async function run(state: State, wanted: (light: Found) => boolean, signal: AbortSignal, draw: () => void): Promise<void> {
  const queue = state.lights.flatMap((light) => {
    const heard = state.heard.get(light.id);
    return wanted(light) && heard !== undefined ? [{ light, endpoint: heard.endpoint }] : [];
  });
  state.running = true;
  for (const { light } of queue) state.phases.set(light.id, { kind: "waiting" });
  draw();
  await queue.reduce(
    (before, { light, endpoint }) =>
      before.then(async () => {
        if (!signal.aborted) await rejoin(state, light, endpoint, draw);
      }),
    Promise.resolve(),
  );
  state.running = false;
  state.finished = true;
  draw();
}

const failed = (state: State) => (light: Found) => state.phases.get(light.id)?.kind === "failed";

function empty(): HTMLElement {
  const link = element("a", "button primary", t("settings.setup.open"));
  link.href = pathOf("setup");
  const fill = element("div", "fill");
  fill.append(notice({ icon: WIFI, title: t("rejoin.none"), body: t("rejoin.none.body"), actions: [link] }));
  return fill;
}

interface Parts {
  section: HTMLElement;
  again: HTMLButtonElement;
  update: HTMLButtonElement;
  retry: HTMLButtonElement;
  done: HTMLButtonElement;
}

function actions(state: State, parts: Parts): HTMLElement {
  const row = element("div", "buttons end");
  if (!state.finished) {
    parts.update.disabled = state.running || [...state.selected].every((id) => !state.heard.has(id));
    row.append(parts.update);
    return row;
  }
  parts.retry.disabled = state.running;
  parts.done.disabled = state.running;
  if (state.lights.some(failed(state))) row.append(parts.retry);
  row.append(parts.done);
  return row;
}

function render(state: State, parts: Parts, draw: () => void): void {
  if (state.lights.length === 0) {
    parts.section.replaceChildren(empty());
    return;
  }
  parts.again.disabled = state.running || state.scan.kind === "scanning";
  const h2 = element("h2", "section-title", t("rejoin.lights"));
  h2.append(help(t("rejoin.lights.help")));
  const tools = element("div", "buttons");
  tools.append(allSwitch(state, selectable(state) && state.heard.size > 0, draw), parts.again);
  const head = element("div", "group-head");
  head.append(h2, tools);
  const group = element("section", "light-group");
  group.append(head);
  if (state.scan.kind === "failed") group.append(alert({ tone: "error", title: t("nearby.failed"), body: explain(state.scan.failure), failure: state.scan.failure }));
  const grid = element("div", "light-grid");
  for (const light of state.lights) grid.append(card(state, light, draw));
  group.append(grid);
  parts.section.replaceChildren(group, actions(state, parts));
}

/** A light that a scan hears for the first time is selected. */
function search(state: State, draw: () => void): void {
  state.scan = { kind: "scanning" };
  draw();
  added().then(
    (list) => {
      state.heard = new Map(list.map((light) => [light.id, light]));
      for (const id of state.heard.keys()) if (!state.seen.has(id) && selectable(state)) state.selected.add(id);
      for (const id of state.heard.keys()) state.seen.add(id);
      state.scan = { kind: "found" };
      draw();
    },
    (failure: unknown) => {
      state.scan = { kind: "failed", failure };
      draw();
    },
  );
}

function wire(state: State, parts: Parts, signal: AbortSignal, draw: () => void): void {
  parts.again.addEventListener("click", () => {
    search(state, draw);
  });
  parts.update.addEventListener("click", () => {
    void run(state, (light) => state.selected.has(light.id), signal, draw);
  });
  parts.retry.addEventListener("click", () => {
    void run(state, failed(state), signal, draw);
  });
  parts.done.addEventListener("click", () => {
    go(pathOf("settings"));
  });
}

/** The lights of the configuration, with the ones that a `ble` scan hears selected. */
export function lightsStep(signal: AbortSignal): HTMLElement {
  const parts: Parts = {
    section: element("section", "scan"),
    again: button(t("setup.again"), { small: true, before: REFRESH }),
    update: button(t("rejoin.update"), { primary: true, before: WIFI }),
    retry: button(t("rejoin.retry"), { before: REFRESH }),
    done: button(t("rejoin.done"), { primary: true, before: CHECK }),
  };
  const state: State = { lights: [], scan: { kind: "scanning" }, heard: new Map(), seen: new Set(), selected: new Set(), phases: new Map(), running: false, finished: false };
  let loaded = false;
  const draw = (): void => {
    if (loaded && parts.section.isConnected) render(state, parts, draw);
  };
  wire(state, parts, signal, draw);
  parts.section.replaceChildren(loading({ block: true, text: t("setup.loading") }));
  devices().then(
    (list) => {
      state.lights = list;
      loaded = true;
      draw();
      if (list.length > 0) search(state, draw);
    },
    (failure: unknown) => {
      parts.section.replaceChildren(alert({ tone: "error", title: t("rejoin.load"), body: explain(failure), failure }));
    },
  );
  return parts.section;
}
