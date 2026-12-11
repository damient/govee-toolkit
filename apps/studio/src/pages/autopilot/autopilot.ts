// Autopilot: the programs that show a room on their own, the switch, and the program that runs.

import { reloader } from "../../core/reload.ts";
import "./autopilot.css";
import { type Autopilot, autopilot, setEnabled } from "../../core/autopilot.ts";
import { type Room, rooms } from "../../core/api.ts";
import { type Targets, targets } from "../remote/targets.ts";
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
import { notice } from "../../components/notice/notice.ts";
import { nowCard } from "./now.ts";
import { programList } from "./programs.ts";
import { title } from "../../components/title/title.ts";

/** The areas whose change the page reads again. */
const AREAS: ReadonlySet<string> = new Set(["autopilot", "rooms", "basic-scenes", "library", "all"]);

/** The switch of the schedules. A start by hand runs with the switch on or off. */
function switchOf(state: Autopilot, shown: (next: Autopilot) => void): HTMLElement {
  const box = element("div", "autopilot-panel autopilot-switch");
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-label", t("autopilot.switch"));
  toggle.setAttribute("aria-checked", String(state.enabled));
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
  view.append(title({ text: t("autopilot.title"), page: "autopilot", end: [addButton(create)] }));
  const body = element("div", "autopilot");
  body.append(loading());
  view.append(body);
  let found: { rooms: Room[]; known: Targets } = { rooms: [], known: { basic: [], stage: [], tracks: [], rooms: [] } };
  let state: Autopilot | null = null;
  const show = (next: Autopilot): void => {
    if (signal.aborted) return;
    state = next;
    const context = { ...found, shown: show };
    const parts: HTMLElement[] = [];
    if (!next.enabled) parts.push(alert({ tone: "info", title: t("autopilot.off") }));
    parts.push(switchOf(next, show));
    const now = nowCard(next, found.known, show);
    if (now !== null) parts.push(now);
    parts.push(element("h2", "section-title autopilot-list-title", t("autopilot.programs")));
    if (next.programs.length === 0) {
      parts.push(notice({ icon: AUTOPILOT, title: t("autopilot.empty.title"), body: t("autopilot.empty.body"), tone: "ember", actions: [addButton(create)] }));
    } else parts.push(programList(next, context));
    body.replaceChildren(...parts);
  };
  const load = reloader(
    () => Promise.all([autopilot(), rooms(), targets()]),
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
