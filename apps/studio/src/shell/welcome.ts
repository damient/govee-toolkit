import "./welcome.css";
import { type Key, t } from "../core/i18n.ts";
import { ARROW, BACK, icon } from "../components/icon/icon.ts";
import { readText, server, writeLocal } from "../core/prefs.ts";
import { element } from "../core/dom.ts";
import { liveDots } from "../components/dots/dots.ts";
import { more } from "../components/fault/fault.ts";
import { pathOf } from "../core/router.ts";
import { scan } from "../core/api.ts";

const WIFI = "M12 18h.01M9.2 15.2a4 4 0 0 1 5.6 0M6.3 12.3a8 8 0 0 1 11.4 0M3.5 9.4a12 12 0 0 1 17 0";
const DONE = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM8 12.5l3 3 5-6";

/** The welcome shows once in each browser, and once in the desktop app. */
const SEEN = "welcomed";

/**
 * macOS refuses the first multicast send while it shows the network dialog,
 * and gives "No route to host". The scan tries again this many times.
 */
const TRIES = 4;
const PAUSE_MS = 2000;

export const welcomed = (): boolean => readText(SEEN) !== null;

interface Action {
  label: string;
  run(): void;
}

/** What a step shows: the content, the main button, and a second action in the bar. */
interface View {
  body: HTMLElement[];
  next?: Action;
  /** A second button beside the main one. */
  other?: Action | undefined;
  skip?: Action;
}

/** `open` is the address of the settings page that changes the answer. */
type System = { ask: Key; fix: Key; open?: { label: Key; url: string } };

/** The desktop app opens this page in System Settings: `main.rs` lets the address through. */
const LOCAL_NETWORK = "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork";

/** The text that names the network dialog of the system, or `null` where the system shows none. */
function system(): System | null {
  const facts = server();
  if (facts?.desktop === null || facts?.desktop === undefined) return null;
  if (facts.os === "macos")
    return { ask: "welcome.network.macos", fix: "welcome.fix.macos", open: { label: "welcome.open.macos", url: LOCAL_NETWORK } };
  if (facts.os === "windows") return { ask: "welcome.network.windows", fix: "welcome.fix.windows" };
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

function button(className: string, action: Action, arrow: boolean): HTMLButtonElement {
  const node = element("button", className, action.label);
  node.type = "button";
  if (arrow) node.append(icon(ARROW));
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
      if (view.other) actions.append(button("button", view.other, false));
      actions.append(button("button primary", view.next, true));
      content.append(actions);
    }
    // The second action stays in the bar, less visible than the main one.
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

function scanning(flow: Flow): void {
  const wait = element("div", "welcome-wait");
  const dots = element("span", "dots wave");
  dots.setAttribute("aria-hidden", "true");
  dots.append(element("i", ""), element("i", ""), element("i", ""));
  wait.append(dots);
  flow.show({ body: [wait, ...text(t("welcome.network.title"), t("setup.scanning"))] });
}

const pause = (ms: number): Promise<void> =>
  new Promise((resolve) => {
    setTimeout(resolve, ms);
  });

/** A scan, tried again while the system dialog can still be open. */
async function patientScan(left = TRIES): Promise<number> {
  try {
    return (await scan()).length;
  } catch (failure) {
    if (left <= 1) throw failure;
    await pause(PAUSE_MS);
    return patientScan(left - 1);
  }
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
  const search = (): void => {
    scanning(flow);
    const again = { label: t("welcome.again"), run: search };
    patientScan().then(
      (count) => {
        if (count > 0) found(count);
        else flow.show({ body: [badge(WIFI), ...text(t("setup.none"), `${t(os.fix)}\n${t("welcome.lan")}`)], next: again, other: settings, skip: later });
      },
      (failure: unknown) => {
        const link = more(failure);
        flow.show({ body: [badge(WIFI), ...text(t("welcome.reach"), t(os.fix)), ...(link ? [link] : [])], next: again, other: settings, skip: later });
      },
    );
  };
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

/**
 * Cover the shell with the welcome until the user goes on. In the desktop app,
 * a step starts the first scan, which makes the system ask for the network.
 * Answer the path to show next.
 */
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
