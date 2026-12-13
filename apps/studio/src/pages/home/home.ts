import "./home.css";
import { ALL, type BarOptions, bar } from "./bar.ts";
import { type Found, type Room, devices, rooms } from "../../core/api.ts";
import { type Status, apply, byLevel, meanLevel } from "../../core/control.ts";
import { loadPresets } from "../../core/presets.ts";
import { type Applied, listen } from "../../core/events.ts";
import { openPanel } from "./panel/panel.ts";
import { HomeCard } from "./card.ts";
import { explain, t } from "../../core/i18n.ts";
import { lightFault } from "../../components/fault/fault.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { readLocal, writeLocal } from "../../core/prefs.ts";
import { alert } from "../../components/alert/alert.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { pathOf } from "../../core/router.ts";
import { ARROW, PLUS, icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { latest } from "../../core/latest.ts";
import { AVAILABLE, available } from "../../core/update.ts";
import { updateAlert } from "../../shell/update.ts";
import { runningAlert } from "./running.ts";
import { saveScene } from "./save-scene.ts";
import { type Favorites, favorites } from "./favorites.ts";
import type { Context } from "../library/cards.ts";
import type { LightState } from "../../core/basic-scenes.ts";

const WAND =
  "M6 21L21 6l-3-3L3 18zM15 6l3 3M9 3a2 2 0 0 0 2 2 2 2 0 0 0-2 2 2 2 0 0 0-2-2 2 2 0 0 0 2-2M19 13a2 2 0 0 0 2 2 2 2 0 0 0-2 2 2 2 0 0 0-2-2 2 2 0 0 0 2-2";

function welcome(view: HTMLElement): void {
  view.classList.add("centered");
  const start = document.createElement("a");
  start.className = "button primary";
  start.href = pathOf("setup");
  start.append(t("home.welcome.start"), icon(ARROW));
  view.append(
    notice({ icon: WAND, title: t("home.welcome.title"), body: t("home.welcome.body"), tone: "ember", level: "h1", actions: [start] }),
  );
}

const matches = (found: Found, query: string): boolean =>
  query === "" || [found.name, found.sku].some((text) => text?.toLowerCase().includes(query) === true);

function addCard(): HTMLAnchorElement {
  const link = element("a", "light-card home-add");
  link.href = pathOf("setup");
  const mark = element("span", "light-icon");
  mark.append(icon(PLUS));
  link.append(mark, element("span", "light-title", t("home.add")));
  return link;
}

async function dimAll(cards: HomeCard[], percent: number): Promise<void> {
  await Promise.all(
    [...byLevel(cards, (card) => card.aim(percent))].map(async ([level, members]) => {
      const answers = await apply(
        members.map((card) => card.found.id),
        { brightness: level },
      );
      for (const answer of answers) {
        const card = members.find((member) => member.found.id === answer.id);
        if (answer.ok) card?.dimmed(level);
        else card?.fail(lightFault(answer.error));
      }
    }),
  );
}

/** `room` gives the tab of the bar. */
function together(cards: HomeCard[], shown: () => HomeCard[], room: () => string): Pick<BarOptions, "refresh" | "level" | "dim" | "save"> {
  const send = latest(
    (percent: number) => dimAll(shown(), percent),
    (failure) => {
      faultToast(failure);
    },
  );
  return {
    async refresh() {
      await Promise.all(cards.map((card) => card.read(true)));
    },
    level: () => meanLevel(shown().map((card) => card.snapshot())),
    dim: send,
    save: (anchor) => void saveScene(shown(), room(), anchor),
  };
}

/** The lights that the power button of the bar turned off. A reload drops them, and so does a light turned on by hand. */
let turnedOff: string[] = [];

/** Answer the IDs that took the change. A failure of the request shows in a toast. */
async function switchAll(cards: HomeCard[], on: boolean): Promise<string[]> {
  try {
    const answers = await apply(
      cards.map((card) => card.found.id),
      { power: on },
    );
    for (const answer of answers) cards.find((card) => card.found.id === answer.id)?.powered(answer, on, true);
    return answers.filter((answer) => answer.ok).map((answer) => answer.id);
  } catch (failure) {
    faultToast(failure);
    return [];
  }
}

async function pressPower(cards: HomeCard[], shown: HomeCard[]): Promise<void> {
  if (turnedOff.length > 0) {
    const done = await switchAll(cards.filter((card) => turnedOff.includes(card.found.id)), true);
    turnedOff = turnedOff.filter((id) => !done.includes(id));
    return;
  }
  const lit = shown.filter((card) => card.on() === true);
  if (lit.length > 0) {
    turnedOff = await switchAll(lit, false);
    return;
  }
  // A light that does not answer has no state: it stays out.
  await switchAll(shown.filter((card) => card.on() === false), true);
}

/** The banner goes before `anchor`: the favorites, under the bar. */
function newer(anchor: HTMLElement, signal: AbortSignal): void {
  const show = (): boolean => {
    if (!anchor.isConnected) return true;
    const update = available();
    if (!update) return false;
    anchor.parentElement?.querySelector(".update-alert")?.remove();
    anchor.before(updateAlert(update));
    return true;
  };
  if (show()) return;
  const later = (): void => {
    if (show()) window.removeEventListener(AVAILABLE, later);
  };
  window.addEventListener(AVAILABLE, later, { signal });
}

function follow(cards: HomeCard[], event: Applied): void {
  for (const card of cards.filter((item) => event.ids.includes(item.found.id))) {
    if (card.snapshot() === null) {
      void card.read();
      continue;
    }
    const change: Partial<Status> = {};
    if (event.power !== undefined) change.on = event.power;
    if (event.brightness !== undefined) change.brightness = event.brightness;
    if (event.color !== undefined) Object.assign(change, { color: event.color, kelvin: 0 });
    if (event.colorTemp !== undefined) change.kelvin = event.colorTemp;
    if (event.scene !== undefined) change.scene = event.scene;
    if (event.hue !== undefined) change.hue = event.hue;
    if (event.music !== undefined) change.music = event.music;
    if (event.musicChange !== undefined) change.musicChange = event.musicChange;
    // A change of look carries `drawing`: it replaces the zones.
    if (event.drawing !== undefined) change.zones = null;
    if (event.zones !== undefined) change.zones = event.zones[card.found.id] ?? null;
    if (Object.keys(change).length > 0) card.update(change);
    if (event.drawing !== undefined) card.drawn(event.drawing);
  }
}

function picked(list: Room[]): string {
  return readLocal("home.room", [ALL, ...list.map((item) => item.id)], ALL);
}

function lightsSection(grid: HTMLElement, none: HTMLElement): HTMLElement {
  const section = element("section", "home-section");
  section.append(element("h2", "home-heading", t("home.lights")), grid, none);
  return section;
}

function appliedOf(light: LightState): Applied {
  const event: Applied = { kind: "applied", ids: [light.device] };
  if (light.on !== undefined) event.power = light.on;
  if (light.on !== true) return event;
  if (light.brightness !== undefined) event.brightness = light.brightness;
  const none = { drawing: null, scene: null, hue: null, music: null, musicChange: null };
  if (light.drawing !== undefined) Object.assign(event, none, { drawing: light.drawing });
  else if (light.zones !== undefined) Object.assign(event, none, { zones: { [light.device]: light.zones } });
  else if (light.scene !== undefined) Object.assign(event, none, { scene: light.scene, hue: light.hue ?? 0 });
  else if (light.music !== undefined) Object.assign(event, none, { music: light.music.effect, musicChange: light.music });
  else if (light.kelvin !== undefined) Object.assign(event, none, { colorTemp: light.kelvin });
  else if (light.color !== undefined) Object.assign(event, none, { color: light.color });
  return event;
}

function namesOf(cards: HomeCard[]): Omit<Context, "reload"> {
  return {
    light: (id) => cards.find((card) => card.found.id === id)?.name ?? id,
    played: (lights) => {
      for (const light of lights) follow(cards, appliedOf(light));
    },
  };
}

/** Fill `cards`, which `follow` reads. Answer the function that shows a new list of rooms. */
function board(box: HTMLElement, lights: Found[], start: Room[], cards: HomeCard[], signal: AbortSignal, row: HTMLElement, running: HTMLElement): (next: Room[]) => void {
  let list = start;
  const grid = element("div", "light-grid");
  const none = element("p", "home-none", t("home.none"));
  const shown = (): HomeCard[] => cards.filter((card) => card.node.hidden !== true);
  const refresh = (): void => {
    if (turnedOff.length > 0) top.show("on");
    else if (shown().some((card) => card.on() === true)) top.show("off");
    else top.show(shown().some((card) => card.on() === false) ? "all" : null);
  };
  const filter = (current: string, query: string): void => {
    writeLocal("home.room", current);
    const members = list.find((item) => item.id === current)?.devices;
    for (const card of cards) {
      card.node.hidden = (members !== undefined && !members.includes(card.found.id)) || !matches(card.found, query);
    }
    none.hidden = shown().length > 0;
    refresh();
  };
  const options = (): BarOptions => ({
    rooms: list,
    room: picked(list),
    pick: filter,
    power() {
      top.busy(true);
      void pressPower(cards, shown()).finally(() => {
        top.busy(false);
        refresh();
      });
    },
    ...together(cards, shown, () => picked(list)),
  });
  let top = bar(options());
  const turnedOn = (): void => {
    turnedOff = [];
    refresh();
  };
  for (const found of lights) cards.push(new HomeCard(found, { changed: refresh, open: openPanel, turnedOn, signal }));
  grid.append(...cards.map((card) => card.node), addCard());
  box.append(top.node, running, row, lightsSection(grid, none));
  newer(row, signal);
  filter(picked(list), "");
  return (next) => {
    list = next;
    const old = top.node;
    top = bar(options());
    old.replaceWith(top.node);
    filter(picked(list), "");
  };
}

export function home(view: HTMLElement, signal: AbortSignal): void {
  // The answer can come after a move to another page: it then fills a detached box.
  const box = document.createElement("div");
  box.className = "home";
  view.append(box);
  // The alerts of the programs that run show under the rooms and the actions.
  const running = runningAlert(signal);
  const cards: HomeCard[] = [];
  let setRooms: ((next: Room[]) => void) | null = null;
  const row: Favorites = favorites(namesOf(cards));
  signal.addEventListener("abort", row.stop);
  const load = (): void => {
    box.replaceChildren(loading({ block: true }));
    row.load();
    Promise.all([devices(), rooms()]).then(
      ([lights, list]) => {
        if (!box.isConnected) return;
        box.replaceChildren();
        cards.length = 0;
        setRooms = null;
        if (lights.length > 0) setRooms = board(box, lights, list, cards, signal, row.node, running);
        else {
          stop();
          box.remove();
          welcome(view);
        }
      },
      (failure: unknown) => {
        box.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
      },
    );
  };
  const reread = (what: string): void => {
    // An open light panel shows the new list through `onPresets`.
    if (what === "presets") loadPresets().catch(() => null);
    else if (what === "rooms" && setRooms) rooms().then((next) => setRooms?.(next), load);
    else if (what === "devices" || what === "all") load();
  };
  const stop = listen((event) => {
    if (event.kind === "applied") follow(cards, event);
    else if (event.kind === "status") cards.find((card) => card.found.id === event.id)?.settle(event.state);
    else if (event.kind === "changed") reread(event.what);
  });
  signal.addEventListener("abort", stop);
  load();
}
