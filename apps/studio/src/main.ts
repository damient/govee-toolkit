import "./styles/fonts.css";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/brand.css";
import "./styles/controls.css";
import { home } from "./pages/home/home.ts";
import { libraryPage, resetLibrary } from "./pages/library/library.ts";
import { playerBar } from "./shell/player.ts";
import { watchCamera } from "./core/insets.ts";
import { type Language, explain, language, load, t, translate } from "./core/i18n.ts";
import { mobile } from "./pages/mobile/mobile.ts";
import { mount, type Page, type Route } from "./shell/nav.ts";
import { panel } from "./pages/panel/panel.ts";
import { currentId } from "./core/router.ts";
import { needsWelcome, welcome } from "./shell/welcome.ts";
import { passedWelcome } from "./core/api.ts";
import { load as loadPrefs, save } from "./core/prefs.ts";
import { rail } from "./shell/rail.ts";
import { settings } from "./pages/settings/settings.ts";
import { remotePage } from "./pages/remote/remote.ts";
import { protect, rooms, setup } from "./pages/setup/setup.ts";
import { rejoinLights, rejoinNetwork } from "./pages/rejoin/rejoin.ts";
import { padsPage } from "./pages/pads/pads.ts";
import { autopilotPage } from "./pages/autopilot/autopilot.ts";
import { resetStage, stagePage } from "./pages/stage/stage.ts";
import { dreamviewPage } from "./pages/dreamview/dreamview.ts";
import { dreamviewShell } from "./shell/dreamview.ts";
import { stageLivePage } from "./pages/stage/live.ts";
import { splash } from "./shell/splash.ts";
import { DEV } from "./core/version.ts";
import { PAGE_ICONS } from "./components/icon/pages.ts";
import { applyTheme, paint } from "./core/theme.ts";
import { CHECK, checkNow } from "./shell/update.ts";
import { watch } from "./core/update.ts";
import { startStats } from "./core/sts.ts";
import { access } from "./core/access.ts";
import { lock } from "./shell/lock.ts";

/** A change of language shows the splash at least this long. */
const LANGUAGE_MS = 700;

const empty = (): void => {};

const top: Page[] = [
  { id: "home", label: "nav.home", render: home, icon: PAGE_ICONS.home },
  {
    id: "library",
    label: "nav.library",
    icon: PAGE_ICONS.library,
    render: libraryPage,
    reset: resetLibrary,
  },
  {
    id: "live",
    label: "nav.live",
    icon: PAGE_ICONS.live,
    min: "desktop",
    render: dreamviewPage,
  },
  {
    id: "stage",
    label: "nav.stage",
    icon: PAGE_ICONS.stage,
    min: "desktop",
    nested: true,
    render: stagePage,
    reset: resetStage,
  },
];

/** The rail shows them after a gap below `top`. */
const tools: Page[] = [
  {
    id: "autopilot",
    label: "nav.autopilot",
    icon: PAGE_ICONS.autopilot,
    nested: true,
    render: autopilotPage,
  },
  { id: "remote", label: "nav.remote", icon: PAGE_ICONS.remote, min: "tablet", render: remotePage },
  {
    id: "mobile",
    label: "nav.mobile",
    min: "desktop",
    render: mobile,
    icon: PAGE_ICONS.mobile,
  },
];

const bottom: Page[] = [
  {
    id: "settings",
    label: "nav.settings",
    width: "narrow",
    render: (view) => {
      settings(view, change);
    },
    icon: PAGE_ICONS.settings,
  },
];

const hidden: Route[] = [
  { id: "setup", label: "nav.setup", render: setup },
  { id: "setup/rooms", label: "nav.setup", render: rooms },
  { id: "setup/access", label: "nav.setup", render: protect },
  { id: "wifi", label: "nav.settings", under: "settings", render: rejoinNetwork },
  { id: "wifi/lights", label: "nav.settings", under: "settings", render: rejoinLights },
  { id: "stage-pads", label: "nav.stage", nested: true, under: "stage", render: padsPage },
  { id: "stage-live", label: "nav.stage", min: "desktop", nested: true, under: "stage", render: stageLivePage },
];

function byId(id: string): HTMLElement {
  const element = document.querySelector<HTMLElement>(`#${id}`);
  if (!element) throw new Error(`#${id} is missing from index.html`);
  return element;
}

paint();
watchCamera();
const screen = splash(byId("splash"), byId("splash-note"));
// In development the splash closes at the end of the boot, with no fade.
if (DEV) byId("splash").style.transition = "none";
let refresh = empty;
let relabelRail = empty;
let relabelCover = empty;

async function relabel(code: Language): Promise<void> {
  await load(code);
  translate();
  relabelRail();
  relabelCover();
  refresh();
}

/** The server asks this client for the access code. Each other request of the API then answers 401. */
let locked = false;

async function boot(): Promise<void> {
  // A server older than Studio has no such route: it admits the client.
  locked = !(await access().catch(() => ({ granted: true }))).granted;
  if (locked) {
    await load(language());
    translate();
    return;
  }
  await loadPrefs();
  applyTheme();
  await load(language());
  translate();
}

function start(): void {
  const app = document.querySelector<HTMLElement>(".app");
  const button = document.querySelector<HTMLButtonElement>("#collapse");
  if (app && button) relabelRail = rail(app, button);
  if (app) playerBar(app);
  if (app) relabelCover = dreamviewShell(app);
  startStats();
  refresh = mount(byId("nav"), byId("view"), [top, tools, bottom], hidden);
  watch();
}

function fail(error: unknown): void {
  screen.fail(t("splash.error", { reason: explain(error) }));
}

function change(code: Language): void {
  const task = async (): Promise<void> => {
    await save({ language: code });
    await relabel(code);
  };
  screen.hold(task, LANGUAGE_MS).catch(fail);
}

// `npm run dev` sends this event when a file in `assets/locales/` changes.
addEventListener("studio:locale", () => {
  relabel(language()).catch(fail);
});

addEventListener(CHECK, () => {
  void checkNow();
});

const PANEL = currentId() === "panel";

try {
  // The splash waits for nothing in the panel and in development.
  await screen.hold(boot, PANEL || DEV ? 0 : undefined);
  if (locked) lock();
  else if (PANEL) {
    const root = document.createElement("main");
    document.body.replaceChildren(root);
    panel(root);
  } else {
    // The welcome comes before the first view, which can reach the network.
    if (await needsWelcome()) history.replaceState(null, "", await welcome());
    start();
    // Only the desktop app reads it: a failure changes nothing in this page.
    await passedWelcome().catch(() => null);
  }
} catch (error) {
  fail(error);
}
