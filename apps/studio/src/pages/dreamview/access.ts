// The permissions of macOS that the modes need: a flow at the first visit, then a line when one is denied.

import { BROWSER } from "../../core/screen-share.ts";
import { type Key, t } from "../../core/i18n.ts";
import { type Mode, type Settings } from "../../core/dreamview.ts";
import { type Permission, type Permissions, type Sources, ask, permissions } from "../../core/dreamview-sources.ts";
import { PANE, badge, text, waiting } from "../../shell/permissions.ts";
import { type Step, covered } from "../../shell/welcome.ts";
import { readText, server, writeLocal } from "../../core/prefs.ts";
import { DONE, MUSIC } from "../../components/icon/icon.ts";
import { PAGE_ICONS } from "../../components/icon/pages.ts";
import { alert } from "../../components/alert/alert.ts";
import { button } from "../../components/button/button.ts";
import { more } from "../../components/fault/fault.ts";

/** The flow shows once in each browser, and once in the desktop app. */
const SEEN = "dreamview.permissions";

const MIC = "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3";

interface Item {
  icon: string;
  title: Key;
  ask: Key;
  fix: Key;
  pane: string;
}

const ITEMS: Record<Permission, Item> = {
  screen: {
    icon: PAGE_ICONS.live.d,
    title: "dreamview.access.screen",
    ask: "dreamview.access.screen.ask",
    fix: "dreamview.access.screen.fix",
    pane: `${PANE}Privacy_ScreenCapture`,
  },
  system_audio: {
    icon: MUSIC,
    title: "dreamview.access.audio",
    ask: "dreamview.access.audio.ask",
    fix: "dreamview.access.audio.fix",
    // On macOS the system audio comes with the Screen Recording permission.
    pane: `${PANE}Privacy_ScreenCapture`,
  },
  microphone: {
    icon: MIC,
    title: "dreamview.access.mic",
    ask: "dreamview.access.mic.ask",
    fix: "dreamview.access.mic.fix",
    pane: `${PANE}Privacy_Microphone`,
  },
};

/** `system_audio` follows `screen` on macOS: one step asks for both. */
const ORDER: readonly Permission[] = ["screen", "microphone"];

/** The desktop app on macOS, on the computer of the server. Elsewhere the system asks for nothing. */
function macos(): boolean {
  const facts = server();
  return facts !== undefined && facts.desktop !== null && facts.os === "macos" && facts.local;
}

const open = (pane: string) => (): void => {
  location.href = pane;
};

function step(kind: Permission): Step {
  const item = ITEMS[kind];
  return (flow) => {
    const later = {
      label: t("welcome.later"),
      run: () => {
        flow.forward();
      },
    };
    const request = (): void => {
      waiting(flow, t(item.title), t("welcome.answer.permission"));
      const signal = flow.signal;
      const fix = (failure?: unknown): void => {
        const link = failure === undefined ? null : more(failure);
        flow.show({
          body: [badge(item.icon), ...text(t(item.title), t(item.fix)), ...(link ? [link] : [])],
          next: { label: t("welcome.retry"), run: request },
          other: { label: t("welcome.open.macos"), run: open(item.pane) },
          skip: later,
        });
      };
      ask(kind).then(
        (answer) => {
          if (signal.aborted) return;
          if (answer[kind] === "granted" || answer[kind] === "not_required") flow.forward();
          else fix();
        },
        (failure: unknown) => {
          if (!signal.aborted) fix(failure);
        },
      );
    };
    flow.show({
      body: [badge(item.icon), ...text(t(item.title), t(item.ask))],
      next: { label: t("dreamview.access.allow"), run: request },
      skip: later,
    });
  };
}

function hello(): Step {
  return (flow) => {
    flow.show({
      body: [badge(PAGE_ICONS.live.d), ...text(t("dreamview.access.title"), t("dreamview.access.body"))],
      next: {
        label: t("welcome.start"),
        run: () => {
          flow.forward();
        },
      },
      skip: {
        label: t("welcome.later"),
        run: () => {
          flow.finish(location.pathname);
        },
      },
    });
  };
}

function ready(): Step {
  return (flow) => {
    flow.show({
      body: [badge(DONE), ...text(t("dreamview.access.ready"), t("dreamview.access.ready.body"))],
      next: {
        label: t("dreamview.open"),
        run: () => {
          flow.finish(location.pathname);
        },
      },
    });
  };
}

/**
 * At the first visit in the desktop app on macOS, cover the page with one step for each permission that the system
 * did not give yet. Resolve when the user goes on, at once elsewhere.
 */
export async function introduce(): Promise<void> {
  if (!macos() || readText(SEEN) !== null) return;
  let found: Permissions;
  try {
    found = await permissions();
  } catch {
    // A server with no DreamView: the page shows the fault.
    return;
  }
  const missing = ORDER.filter((kind) => found[kind] === "undetermined" || found[kind] === "denied");
  if (missing.length > 0)
    await covered(t("dreamview.access.title"), [hello(), ...missing.map((kind) => step(kind)), ready()]);
  writeLocal(SEEN, "1");
}

/** The permissions that `mode` needs with `settings`: Music needs the one of its source alone. */
export function needs(mode: Mode, settings: Settings): Permission[] {
  if (mode === "screen") return settings.screen.display === BROWSER ? [] : ["screen"];
  return [settings.music.source.kind === "input" ? "microphone" : "system_audio"];
}

/** macOS gives `undetermined`, never `denied`, for a Screen Recording permission that is off. */
function off(kind: Permission, access: Permissions[Permission]): boolean {
  return access === "denied" || (kind !== "microphone" && access === "undetermined" && readText(SEEN) !== null);
}

/** A line for each permission of `kinds` that the system denies, with the link to its pane. */
export function deniedLines(found: Permissions, kinds: Permission[]): HTMLElement[] {
  return kinds
    .filter((kind) => off(kind, found[kind]))
    .map((kind) => {
      const link = button(t("welcome.open.macos"));
      link.addEventListener("click", open(ITEMS[kind].pane));
      return alert({
        tone: "warning",
        title: t("dreamview.access.denied", { name: t(ITEMS[kind].title) }),
        actions: [link],
      });
    });
}

/**
 * A line when the source that `mode` reads did not open: the screen, or the audio device of the chosen kind. The
 * fix of the permission shows when the system did not give it.
 */
export function sourceLines(found: Sources, access: Permissions | null, mode: Mode, settings: Settings): HTMLElement[] {
  const kind = settings.music.source.kind;
  const fault = mode === "screen" ? found.faults.displays : kind === "input" ? found.faults.inputs : found.faults.outputs;
  if (fault === undefined || (mode === "screen" && settings.screen.display === BROWSER)) return [];
  const [permission] = needs(mode, settings);
  const given = access === null || permission === undefined || ["granted", "not_required"].includes(access[permission]);
  // The Screen block marks a display fault beside its picker. A line stays when the user must give a permission.
  if (mode === "screen" && given) return [];
  const link = button(t("welcome.open.macos"));
  if (permission !== undefined) link.addEventListener("click", open(ITEMS[permission].pane));
  return [
    alert({
      tone: "warning",
      title: t(mode === "screen" ? "dreamview.fault.screen" : "dreamview.fault.audio"),
      ...(given || permission === undefined ? {} : { body: t(ITEMS[permission].fix) }),
      failure: new Error(fault),
      ...(given || !macos() ? {} : { actions: [link] }),
    }),
  ];
}
