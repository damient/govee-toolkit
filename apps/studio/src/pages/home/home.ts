import "./home.css";
import { ALL, type BarOptions, bar } from "./bar.ts";
import { type Found, type Room, devices, rooms } from "../../core/api.ts";
import { type Status, apply } from "../../core/control.ts";
import { loadPresets } from "../../core/presets.ts";
import { type Applied, listen } from "../../core/events.ts";
import { openPanel } from "./panel/panel.ts";
import { HomeCard } from "./card.ts";
import { explain, t } from "../../core/i18n.ts";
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

function meanLevel(cards: HomeCard[]): number {
  const levels = cards.flatMap((card) => {
    const state = card.snapshot();
    return state?.on === true && state.brightness !== null ? [state.brightness] : [];
  });
  return levels.length > 0 ? Math.round(levels.reduce((sum, level) => sum + level, 0) / levels.length) : 100;
}

/** The lights that take one level share one request. */
async function dimAll(cards: HomeCard[], percent: number): Promise<void> {
  const groups = new Map<number, HomeCard[]>();
  for (const card of cards) {
    const level = card.aim(percent);
    if (level !== null) groups.set(level, [...(groups.get(level) ?? []), card]);
  }
  await Promise.all(
    [...groups].map(async ([level, members]) => {
      const answers = await apply(
        members.map((card) => card.found.id),
        { brightness: level },
      );
      for (const answer of answers) {
        const card = members.find((member) => member.found.id === answer.id);
        if (answer.ok) card?.dimmed(level);
        else card?.fail(answer.error ?? "");
      }
    }),
  );
}

function together(cards: HomeCard[], shown: () => HomeCard[], box: HTMLElement): Pick<BarOptions, "refresh" | "level" | "dim"> {
  const send = latest(
    (percent: number) => dimAll(shown(), percent),
    (failure) => {
      box.append(alert({ tone: "error", title: explain(failure) }));
    },
  );
  return {
    async refresh() {
      await Promise.all(cards.map((card) => card.read(true)));
    },
    level: () => meanLevel(shown()),
    dim: send,
  };
}

/** The lights that the power button of the bar turned off. A reload drops them, and so does a light turned on by hand. */
let turnedOff: string[] = [];

/** Answer the IDs that took the change. A failure of the request shows in `box`. */
async function switchAll(cards: HomeCard[], on: boolean, box: HTMLElement): Promise<string[]> {
  try {
    const answers = await apply(
      cards.map((card) => card.found.id),
      { power: on },
    );
    for (const answer of answers) cards.find((card) => card.found.id === answer.id)?.powered(answer, on, true);
    return answers.filter((answer) => answer.ok).map((answer) => answer.id);
  } catch (failure) {
    box.append(alert({ tone: "error", title: explain(failure) }));
    return [];
  }
}

async function pressPower(cards: HomeCard[], shown: HomeCard[], box: HTMLElement): Promise<void> {
  if (turnedOff.length > 0) {
    const done = await switchAll(cards.filter((card) => turnedOff.includes(card.found.id)), true, box);
    turnedOff = turnedOff.filter((id) => !done.includes(id));
    return;
  }
  const lit = shown.filter((card) => card.on() === true);
  if (lit.length > 0) {
    turnedOff = await switchAll(lit, false, box);
    return;
  }
  // A light that does not answer has no state: it stays out.
  await switchAll(shown.filter((card) => card.on() === false), true, box);
}

/** The alert goes before the grid, now or when the daily check finds a release. */
function newer(grid: HTMLElement, signal: AbortSignal): void {
  const show = (): boolean => {
    if (!grid.isConnected) return true;
    const update = available();
    if (!update) return false;
    grid.parentElement?.querySelector(".update-alert")?.remove();
    grid.before(updateAlert(update));
    return true;
  };
  if (show()) return;
  const later = (): void => {
    if (show()) window.removeEventListener(AVAILABLE, later);
  };
  window.addEventListener(AVAILABLE, later, { signal });
}

/** Show on the cards a change that another page sent. */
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
    if (Object.keys(change).length > 0) card.update(change);
    if (event.drawing !== undefined) card.drawn(event.drawing);
  }
}

/** The room tab that this browser keeps, or "All" when the room is gone. */
function picked(list: Room[]): string {
  return readLocal("home.room", [ALL, ...list.map((item) => item.id)], ALL);
}

/** Fill `cards`, which `follow` reads. Answer the function that shows a new list of rooms. */
function board(box: HTMLElement, lights: Found[], start: Room[], cards: HomeCard[], signal: AbortSignal): (next: Room[]) => void {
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
      void pressPower(cards, shown(), box).finally(() => {
        top.busy(false);
        refresh();
      });
    },
    ...together(cards, shown, box),
  });
  let top = bar(options());
  const turnedOn = (): void => {
    turnedOff = [];
    refresh();
  };
  for (const found of lights) cards.push(new HomeCard(found, { changed: refresh, open: openPanel, turnedOn }));
  grid.append(...cards.map((card) => card.node), addCard());
  box.append(top.node, grid, none);
  newer(grid, signal);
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
  const cards: HomeCard[] = [];
  let setRooms: ((next: Room[]) => void) | null = null;
  const load = (): void => {
    box.replaceChildren(loading({ block: true }));
    Promise.all([devices(), rooms()]).then(
      ([lights, list]) => {
        if (!box.isConnected) return;
        box.replaceChildren();
        cards.length = 0;
        setRooms = null;
        if (lights.length > 0) setRooms = board(box, lights, list, cards, signal);
        else {
          stop();
          box.remove();
          welcome(view);
        }
      },
      (failure: unknown) => {
        box.replaceChildren(alert({ tone: "error", title: explain(failure) }));
      },
    );
  };
  const stop = listen((event) => {
    if (event.kind === "applied") follow(cards, event);
    else if (event.kind === "status") cards.find((card) => card.found.id === event.id)?.settle(event.state);
    // An open light panel shows the new list through `onPresets`.
    else if (event.what === "presets") loadPresets().catch(() => null);
    else if (event.what === "rooms" && setRooms) rooms().then((next) => setRooms?.(next), load);
    else load();
  });
  signal.addEventListener("abort", stop);
  load();
}
