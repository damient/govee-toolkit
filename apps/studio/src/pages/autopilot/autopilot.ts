// Autopilot: the programs that show a room on their own, the switch, and the programs that run.

import { reloader } from "../../core/reload.ts";
import "./autopilot.css";
import { type Autopilot, autopilot, setEnabled } from "../../core/autopilot.ts";
import { type Room, rooms } from "../../core/api.ts";
import { type Targets, none, targets } from "../remote/targets.ts";
import { go } from "../../core/router.ts";
import { programPage } from "./editor.ts";
import { explain, t } from "../../core/i18n.ts";
import { AUTOPILOT, PLUS } from "../../components/icon/icon.ts";
import { alert } from "../../components/alert/alert.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";
import { empty } from "../../components/empty/empty.ts";
import { nowCards } from "./now.ts";
import { programList } from "./programs.ts";
import { title } from "../../components/title/title.ts";
import { switchButton } from "../../components/switch/switch.ts";

/** The areas whose change the page reads again. */
const AREAS: ReadonlySet<string> = new Set(["autopilot", "rooms", "basic-scenes", "library", "all"]);

/** The switch of the schedules. A start by hand runs with the switch on or off. */
function switchOf(state: Autopilot, shown: (next: Autopilot) => void): HTMLElement {
  const box = element("div", "autopilot-panel autopilot-switch");
  const toggle = switchButton(state.enabled, t("autopilot.switch"));
  toggle.addEventListener("click", () => {
    toggle.disabled = true;
    setEnabled(!state.enabled).then(shown, (failure: unknown) => {
      toggle.disabled = false;
      faultToast(failure);
    });
  });
  const label = element("span", "autopilot-name", t("autopilot.switch"));
  box.append(toggle, label, help(t("autopilot.switch.help")));
  return box;
}

function addButton(open: () => void): HTMLButtonElement {
  const node = button(t("autopilot.add"), { primary: true, before: PLUS });
  node.addEventListener("click", open);
  return node;
}

function create(): void {
  go("/autopilot/new");
}

function listPage(view: HTMLElement, signal: AbortSignal): void {
  const add = addButton(create);
  view.append(title({ text: t("autopilot.title"), page: "autopilot", end: [add] }));
  const body = element("div", "autopilot");
  body.append(loading());
  view.append(body);
  let found: { rooms: Room[]; known: Targets } = { rooms: [], known: none };
  let state: Autopilot | null = null;
  const show = (next: Autopilot): void => {
    if (signal.aborted) return;
    state = next;
    const context = { ...found, shown: show };
    add.hidden = next.programs.length === 0;
    if (next.programs.length === 0) {
      body.replaceChildren(empty({ icon: AUTOPILOT, title: t("autopilot.empty.title"), body: t("autopilot.empty.body"), actions: [addButton(create)] }));
      return;
    }
    const parts: HTMLElement[] = [];
    if (!next.enabled) parts.push(alert({ tone: "info", title: t("autopilot.off") }));
    parts.push(
      switchOf(next, show),
      ...nowCards(next, found.known, show),
      element("h2", "section-title autopilot-list-title", t("autopilot.programs")),
      programList(next, context),
    );
    body.replaceChildren(...parts);
  };
  const load = reloader(
    () => {
      const list = rooms();
      return Promise.all([autopilot(), list, targets(list)]);
    },
    signal,
    ([next, list, known]) => {
      found = { rooms: list, known };
      show(next);
    },
    (failure) => {
      body.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
  const stop = listen((event) => {
    if (event.kind === "autopilot" && state !== null) show({ ...state, status: event.status });
    else if (event.kind === "changed" && AREAS.has(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}

/** `/autopilot` lists the programs. A path under it shows the page of one program. */
export function autopilotPage(view: HTMLElement, signal: AbortSignal): void {
  if (location.pathname.replace(/\/+$/u, "") === "/autopilot") listPage(view, signal);
  else programPage(view, signal);
}
