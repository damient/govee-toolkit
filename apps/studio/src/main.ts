import "./styles/fonts.css";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/brand.css";
import "./styles/controls.css";
import { home } from "./pages/home/home.ts";
import { libraryPage } from "./pages/library/library.ts";
import { playerBar } from "./shell/player.ts";
import { watchCamera } from "./core/insets.ts";
import { type Language, explain, language, load, t, translate } from "./core/i18n.ts";
import { mobile } from "./pages/mobile/mobile.ts";
import { mount, type Page, type Route } from "./shell/nav.ts";
import { panel } from "./pages/panel/panel.ts";
import { currentId } from "./core/router.ts";
import { welcome, welcomed } from "./shell/welcome.ts";
import { passedWelcome } from "./core/api.ts";
import { load as loadPrefs, save } from "./core/prefs.ts";
import { rail } from "./shell/rail.ts";
import { settings } from "./pages/settings/settings.ts";
import { remotePage } from "./pages/remote/remote.ts";
import { rooms, setup } from "./pages/setup/setup.ts";
import { rejoinLights, rejoinNetwork } from "./pages/rejoin/rejoin.ts";
import { padsPage } from "./pages/pads/pads.ts";
import { autopilotPage } from "./pages/autopilot/autopilot.ts";
import { watchAutopilot } from "./shell/autopilot.ts";
import { stagePage } from "./pages/stage/stage.ts";
import { stageLivePage } from "./pages/stage/live.ts";
import { splash } from "./shell/splash.ts";
import { DEV } from "./core/version.ts";
import { AUTOPILOT, PADS, PADS_LIT, STAGE } from "./components/icon/icon.ts";
import { applyTheme, paint } from "./core/theme.ts";
import { CHECK, checkNow } from "./shell/update.ts";
import { watch } from "./core/update.ts";

/** A change of language shows the splash at least this long. */
const LANGUAGE_MS = 700;

const empty = (): void => {};

const LIBRARY = "M5 4h4v16H5zM9 4h4v16H9zM14 5l4-1 3 15-4 1z";

const top: Page[] = [
  { id: "home", label: "nav.home", render: home, icon: "M5 12H3l9-9 9 9h-2M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-7M9 21v-6h6v6" },
  {
    id: "library",
    label: "nav.library",
    icon: LIBRARY,
    render: libraryPage,
  },
  {
    id: "pads",
    label: "nav.pads",
    icon: PADS,
    solid: PADS_LIT,
    render: padsPage,
  },
  {
    id: "autopilot",
    label: "nav.autopilot",
    icon: AUTOPILOT,
    nested: true,
    render: autopilotPage,
  },
  {
    id: "stage",
    label: "nav.stage",
    icon: STAGE,
    min: "desktop",
    nested: true,
    render: stagePage,
  },
];

const bottom: Page[] = [
  {
    id: "mobile",
    label: "nav.mobile",
    min: "desktop",
    render: mobile,
    icon: "M6 5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2zM11 4h2M12 17v.01",
  },
  {
    id: "settings",
    label: "nav.settings",
    width: "narrow",
    render: (view) => {
      settings(view, change);
    },
    icon: "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM10.3 4.3a1.7 1.7 0 0 1 3.4 0 1.7 1.7 0 0 0 2.6 1.1 1.7 1.7 0 0 1 2.3 2.3 1.7 1.7 0 0 0 1.1 2.6 1.7 1.7 0 0 1 0 3.4 1.7 1.7 0 0 0-1.1 2.6 1.7 1.7 0 0 1-2.3 2.3 1.7 1.7 0 0 0-2.6 1.1 1.7 1.7 0 0 1-3.4 0 1.7 1.7 0 0 0-2.6-1.1 1.7 1.7 0 0 1-2.3-2.3 1.7 1.7 0 0 0-1.1-2.6 1.7 1.7 0 0 1 0-3.4 1.7 1.7 0 0 0 1.1-2.6 1.7 1.7 0 0 1 2.3-2.3 1.7 1.7 0 0 0 2.6-1.1z",
  },
];

const hidden: Route[] = [
  { id: "setup", label: "nav.setup", render: setup },
  { id: "setup/rooms", label: "nav.setup", render: rooms },
  { id: "wifi", label: "nav.settings", under: "settings", render: rejoinNetwork },
  { id: "wifi/lights", label: "nav.settings", under: "settings", render: rejoinLights },
  { id: "remote", label: "nav.settings", width: "narrow", under: "settings", render: remotePage },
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

async function relabel(code: Language): Promise<void> {
  await load(code);
  translate();
  relabelRail();
  refresh();
}

async function boot(): Promise<void> {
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
  watchAutopilot();
  refresh = mount(byId("nav"), byId("view"), top, bottom, hidden);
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
  if (PANEL) {
    const root = document.createElement("main");
    document.body.replaceChildren(root);
    panel(root);
  } else {
    // The welcome comes before the first view, which can reach the network.
    if (!welcomed()) history.replaceState(null, "", await welcome());
    start();
    // Only the desktop app reads it: a failure changes nothing in this page.
    await passedWelcome().catch(() => null);
  }
} catch (error) {
  fail(error);
}
