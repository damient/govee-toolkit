import "./welcome.css";
import { type Key, t } from "../core/i18n.ts";
import { ARROW, BACK, DONE, WIFI, icon } from "../components/icon/icon.ts";
import { readText, server, writeLocal } from "../core/prefs.ts";
import { element } from "../core/dom.ts";
import { liveDots } from "../components/dots/dots.ts";
import { loading } from "../components/loading/loading.ts";
import { button } from "../components/button/button.ts";
import { more } from "../components/fault/fault.ts";
import { pathOf } from "../core/router.ts";
import { type Searched, finder } from "./finder.ts";
import { afterAnswer } from "../core/api.ts";

/** The welcome shows once in each browser, and once in the desktop app. */
const SEEN = "welcomed";

const LOOPBACK = new Set(["127.0.0.1", "localhost", "[::1]"]);

/** Only the computer can turn on the share, so it passed the welcome before a phone connects to the desktop app. */
const remoteOfDesktop = (): boolean => (server()?.desktop ?? null) !== null && !LOOPBACK.has(location.hostname);

export const welcomed = (): boolean => readText(SEEN) !== null || remoteOfDesktop();

interface Action {
  label: string;
  run(): void;
}

interface View {
  body: HTMLElement[];
  next?: Action;
  /** A second button beside the main one. */
  other?: Action | undefined;
  skip?: Action;
}

/** `answer` shows while the dialog of the system is open. `open` is the settings page that changes the answer. */
type System = { ask: Key; answer: Key; fix: Key; open?: { label: Key; url: string } };

/** The desktop app opens this page in System Settings: `main.rs` lets the address through. */
const LOCAL_NETWORK = "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork";

/** The text that names the network dialog of the system, or `null` where the system shows none. */
function system(): System | null {
  const facts = server();
  if (facts === undefined || facts.desktop === null || remoteOfDesktop()) return null;
  if (facts.os === "macos")
    return {
      ask: "welcome.network.macos",
      answer: "welcome.answer.macos",
      fix: "welcome.fix.macos",
      open: { label: "welcome.open.macos", url: LOCAL_NETWORK },
    };
  if (facts.os === "windows") return { ask: "welcome.network.windows", answer: "welcome.answer.windows", fix: "welcome.fix.windows" };
  return null;
}

function badge(d: string): HTMLElement {
  const node = element("span", "welcome-badge");
  node.append(icon(d));
  return node;
}

function text(title: string, body: string): HTMLElement[] {
  return [element("h1", "welcome-title", title), element("p", "welcome-body", body)];
}

function actionButton(primary: boolean, action: Action, arrow: boolean): HTMLButtonElement {
  const node = button(action.label, { primary, ...(arrow ? { after: ARROW } : {}) });
  node.addEventListener("click", () => {
    action.run();
  });
  return node;
}

class Flow {
  private readonly main = element("div", "welcome-step");
  private readonly back = element("button", "button welcome-back");
  private readonly progress = element("ol", "welcome-progress");
  private readonly skip = element("button", "button welcome-skip");
  private skipAction: Action | undefined;
  private readonly steps: ((flow: Flow) => void)[];
  private shown = new AbortController();
  private at = 0;
  readonly finish: (path: string) => void;

  constructor(screen: HTMLElement, steps: ((flow: Flow) => void)[], finish: (path: string) => void) {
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

function hello(flow: Flow, last: boolean): void {
  const hero = element("div", "welcome-hero");
  hero.append(liveDots("welcome-dots", "wave", flow.signal));
  flow.show({
    body: [hero, ...text(t("welcome.title"), t("welcome.body"))],
    next: {
      label: t("welcome.start"),
      run: () => {
        if (last) flow.finish(location.pathname);
        else flow.forward();
      },
    },
  });
}

function scanning(flow: Flow, body: string): void {
  const box = element("div", "welcome-wait");
  box.append(loading({ size: "l" }));
  flow.show({ body: [box, ...text(t("welcome.network.title"), body)] });
}

/** The first scan makes the system ask for the network. */
function network(flow: Flow, os: System, found: (count: number) => void): void {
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

function ready(flow: Flow, count: number): void {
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

function stepsFor(os: System | null): ((flow: Flow) => void)[] {
  if (os === null) {
    return [
      (flow) => {
        hello(flow, true);
      },
    ];
  }
  let count = 0;
  return [
    (flow) => {
      hello(flow, false);
    },
    (flow) => {
      network(flow, os, (value) => {
        count = value;
        flow.forward();
      });
    },
    (flow) => {
      ready(flow, count);
    },
  ];
}

/** Cover the shell with the welcome until the user goes on. Answer the path to show next. */
export function welcome(): Promise<string> {
  const screen = element("div", "welcome");
  screen.setAttribute("role", "dialog");
  screen.setAttribute("aria-modal", "true");
  screen.setAttribute("aria-label", t("welcome.title"));
  document.body.append(screen);
  return new Promise((resolve) => {
    const flow = new Flow(screen, stepsFor(system()), (path) => {
      writeLocal(SEEN, "1");
      screen.classList.add("leaving");
      setTimeout(() => {
        screen.remove();
      }, 400);
      resolve(path);
    });
    flow.go(0);
  });
}
