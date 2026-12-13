import "./welcome.css";
import { type Key, t } from "../core/i18n.ts";
import { ARROW, BACK, DONE, WIFI, icon } from "../components/icon/icon.ts";
import { type Action, PANE, type Steps, type View, badge, macosSteps, text, waiting } from "./permissions.ts";
import { readText, server, writeLocal } from "../core/prefs.ts";
import { element } from "../core/dom.ts";
import { liveDots } from "../components/dots/dots.ts";
import { button } from "../components/button/button.ts";
import { more } from "../components/fault/fault.ts";
import { pathOf } from "../core/router.ts";
import { type Searched, finder } from "./finder.ts";
import { afterAnswer, devices } from "../core/api.ts";

/** The welcome shows once in each browser, and once in the desktop app. */
const SEEN = "welcomed";

/** The network dialog of the system and the first search belong to the computer that runs the server. */
const remoteClient = (): boolean => {
  const facts = server();
  return facts !== undefined && !facts.local;
};

/** The width of the tab bar in `shell.css`. */
const PHONE = "(max-width: 700px)";

/**
 * A client on another computer gets the welcome only while the server knows no light, as a server with no screen
 * has. A phone never gets it. A failed read of the lights skips the welcome: Home shows the fault.
 */
export async function needsWelcome(): Promise<boolean> {
  if (readText(SEEN) !== null) return false;
  if (!remoteClient()) return true;
  if (matchMedia(PHONE).matches) return false;
  return (await devices().catch(() => null))?.length === 0;
}

/**
 * `answer` shows while the dialog of the system is open. `open` is the settings page that changes the answer.
 * `after` are the steps after the network.
 */
type System = { ask: Key; answer: Key; fix: Key; open?: { label: Key; url: string }; after: ((flow: Steps) => void)[] };

const LOCAL_NETWORK = `${PANE}Privacy_LocalNetwork`;

/** The text that names the network dialog of the system, or `null` where the system shows none. */
function system(): System | null {
  const facts = server();
  if (facts === undefined || facts.desktop === null || remoteClient()) return null;
  if (facts.os === "macos")
    return {
      ask: "welcome.network.macos",
      answer: "welcome.answer.macos",
      fix: "welcome.fix.macos",
      open: { label: "welcome.open.macos", url: LOCAL_NETWORK },
      after: macosSteps,
    };
  if (facts.os === "windows") return { ask: "welcome.network.windows", answer: "welcome.answer.windows", fix: "welcome.fix.windows", after: [] };
  return null;
}

function actionButton(primary: boolean, action: Action, arrow: boolean): HTMLButtonElement {
  const node = button(action.label, { primary, ...(arrow ? { after: ARROW } : {}) });
  node.addEventListener("click", () => {
    action.run();
  });
  return node;
}

/** The flow that a step gets. `finish` closes the flow and answers `path`. */
type Flowing = Steps & { finish: (path: string) => void };

/** A step of a flow in the style of the welcome. */
export type Step = (flow: Flowing) => void;

class Flow implements Steps {
  private readonly main = element("div", "welcome-step");
  private readonly back = element("button", "button welcome-back");
  private readonly progress = element("ol", "welcome-progress");
  private readonly skip = element("button", "button welcome-skip");
  private skipAction: Action | undefined;
  private readonly steps: Step[];
  private shown = new AbortController();
  private at = 0;
  readonly finish: (path: string) => void;

  constructor(screen: HTMLElement, steps: Step[], finish: (path: string) => void) {
    this.steps = steps;
    this.finish = (path) => {
      this.shown.abort();
      finish(path);
    };
    this.back.type = "button";
    this.back.append(icon(BACK), t("welcome.back"));
    this.back.addEventListener("click", () => {
      this.go(this.at - 1);
    });
    this.skip.type = "button";
    this.skip.addEventListener("click", () => {
      this.skipAction?.run();
    });
    for (const _ of steps) this.progress.append(element("li", ""));
    this.progress.hidden = steps.length < 2;
    const bar = element("footer", "welcome-bar");
    bar.append(this.back, this.progress, this.skip);
    screen.append(this.main, bar);
  }

  /** Aborts when the step goes. */
  get signal(): AbortSignal {
    return this.shown.signal;
  }

  go(index: number): void {
    this.at = Math.max(0, Math.min(index, this.steps.length - 1));
    this.back.classList.toggle("off", this.at === 0);
    for (const [i, item] of [...this.progress.children].entries()) item.classList.toggle("on", i <= this.at);
    this.shown.abort();
    this.shown = new AbortController();
    this.steps[this.at]?.(this);
  }

  forward(): void {
    this.go(this.at + 1);
  }

  show(view: View): void {
    const content = element("div", "welcome-content");
    content.append(...view.body);
    if (view.next) {
      const actions = element("div", "welcome-actions");
      if (view.other) actions.append(actionButton(false, view.other, false));
      actions.append(actionButton(true, view.next, true));
      content.append(actions);
    }
    this.skipAction = view.skip;
    // Hidden, not removed: the bar keeps its height from one step to the next.
    this.skip.classList.toggle("off", view.skip === undefined);
    this.skip.textContent = view.skip?.label ?? "";
    this.main.replaceChildren(content);
    content.querySelector<HTMLButtonElement>(".primary")?.focus();
  }
}

/** `last` is the path that the welcome opens when this is its one step, or `null` when steps follow. */
function hello(flow: Flowing, last: string | null): void {
  const hero = element("div", "welcome-hero");
  hero.append(liveDots("welcome-dots", "wave", flow.signal));
  flow.show({
    body: [hero, ...text(t("welcome.title"), t("welcome.body"))],
    next: {
      label: t("welcome.start"),
      run: () => {
        if (last === null) flow.forward();
        else flow.finish(last);
      },
    },
  });
}

function scanning(flow: Flowing, body: string): void {
  waiting(flow, t("welcome.network.title"), body);
}

/** The first scan makes the system ask for the network. */
function network(flow: Flowing, os: System, found: (count: number) => void): void {
  const later = {
    label: t("welcome.later"),
    run: () => {
      found(0);
    },
  };
  const place = os.open;
  const settings = place && {
    label: t(place.label),
    run: () => {
      location.href = place.url;
    },
  };
  const again = {
    label: t("welcome.again"),
    run: () => {
      search();
    },
  };
  const wait = (body: Key): void => {
    scanning(flow, t(body));
  };
  const search = finder(flow.signal, wait, os.answer, (result: Searched) => {
    if ("count" in result) {
      if (result.count > 0) {
        found(result.count);
        return;
      }
      flow.show({ body: [badge(WIFI), ...text(t("setup.none"), `${t(os.fix)}\n${t("welcome.lan")}`)], next: again, other: settings, skip: later });
    } else {
      const link = more(result.failure);
      flow.show({ body: [badge(WIFI), ...text(t("welcome.reach"), t(os.fix)), ...(link ? [link] : [])], next: again, other: settings, skip: later });
    }
    afterAnswer(search, flow.signal);
  });
  flow.show({
    body: [badge(WIFI), ...text(t("welcome.network.title"), t(os.ask))],
    next: { label: t("welcome.network.go"), run: search },
    skip: later,
  });
}

function ready(flow: Flowing, count: number): void {
  const title = count === 0 ? t("welcome.ready") : t(count === 1 ? "welcome.found.one" : "welcome.found.other", { count: String(count) });
  flow.show({
    body: [badge(DONE), ...text(title, t(count === 0 ? "welcome.ready.body" : "welcome.found.body"))],
    next: {
      label: t("home.welcome.start"),
      run: () => {
        flow.finish(pathOf("setup"));
      },
    },
    skip: {
      label: t("welcome.home"),
      run: () => {
        flow.finish(pathOf("home"));
      },
    },
  });
}

function stepsFor(os: System | null): Step[] {
  if (os === null) {
    const next = remoteClient() ? pathOf("setup") : location.pathname;
    return [
      (flow) => {
        hello(flow, next);
      },
    ];
  }
  let count = 0;
  return [
    (flow) => {
      hello(flow, null);
    },
    (flow) => {
      network(flow, os, (value) => {
        count = value;
        flow.forward();
      });
    },
    ...os.after,
    (flow) => {
      ready(flow, count);
    },
  ];
}


/** Cover the shell with the steps of `steps` until the user goes on. `label` names the dialog. Answer the path to show next. */
export function covered(label: string, steps: Step[]): Promise<string> {
  const screen = element("div", "welcome");
  screen.setAttribute("role", "dialog");
  screen.setAttribute("aria-modal", "true");
  screen.setAttribute("aria-label", label);
  document.body.append(screen);
  return new Promise((resolve) => {
    const flow = new Flow(screen, steps, (path) => {
      screen.classList.add("leaving");
      setTimeout(() => {
        screen.remove();
      }, 400);
      resolve(path);
    });
    flow.go(0);
  });
}

/** Cover the shell with the welcome until the user goes on. Answer the path to show next. */
export async function welcome(): Promise<string> {
  const path = await covered(t("welcome.title"), stepsFor(system()));
  writeLocal(SEEN, "1");
  return path;
}
