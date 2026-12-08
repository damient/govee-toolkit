import { type Key, t } from "../core/i18n.ts";
import { icon } from "../components/icon/icon.ts";
import { element } from "../core/dom.ts";
import { loading } from "../components/loading/loading.ts";
import { more } from "../components/fault/fault.ts";
import { library } from "../core/library.ts";
import { nearby } from "../core/ble.ts";

export interface Action {
  label: string;
  run(): void;
}

export interface View {
  body: HTMLElement[];
  next?: Action;
  /** A second button beside the main one. */
  other?: Action | undefined;
  skip?: Action;
}

/** The part of the welcome flow that a step uses. */
export interface Steps {
  readonly signal: AbortSignal;
  show(view: View): void;
  forward(): void;
}

const FOLDER = "M4 6a2 2 0 0 1 2-2h4l2 2h6a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z";
const BLUETOOTH = "M7 7l10 10-5 5V2l5 5L7 17";

export function badge(d: string): HTMLElement {
  const node = element("span", "welcome-badge");
  node.append(icon(d));
  return node;
}

export function text(title: string, body: string): HTMLElement[] {
  return [element("h1", "welcome-title", title), element("p", "welcome-body", body)];
}

/** A spinner over the text, while a dialog of the system is open. */
export function waiting(flow: Steps, title: string, body: string): void {
  const box = element("div", "welcome-wait");
  box.append(loading({ size: "l" }));
  flow.show({ body: [box, ...text(title, body)] });
}

/** The desktop app opens these pages in System Settings: `main.rs` lets the addresses through. */
export const PANE = "x-apple.systempreferences:com.apple.preference.security?";

interface Permission {
  icon: string;
  title: Key;
  ask: Key;
  go: Key;
  fix: Key;
  pane: string;
  /** The first request that reaches the resource: macOS shows its dialog then. */
  reach(): Promise<unknown>;
}

const FILES: Permission = {
  icon: FOLDER,
  title: "welcome.files.title",
  ask: "welcome.files.macos",
  go: "welcome.files.go",
  fix: "welcome.files.fix",
  pane: `${PANE}Privacy_FilesAndFolders`,
  reach: library,
};

const BLE: Permission = {
  icon: BLUETOOTH,
  title: "welcome.ble.title",
  ask: "welcome.ble.macos",
  go: "welcome.ble.go",
  fix: "welcome.ble.fix",
  pane: `${PANE}Privacy_Bluetooth`,
  reach: nearby,
};

function permission(flow: Steps, item: Permission): void {
  const later = {
    label: t("welcome.later"),
    run: () => {
      flow.forward();
    },
  };
  const ask = (): void => {
    waiting(flow, t(item.title), t("welcome.answer.permission"));
    const signal = flow.signal;
    item.reach().then(
      () => {
        if (!signal.aborted) flow.forward();
      },
      (failure: unknown) => {
        if (signal.aborted) return;
        const link = more(failure);
        flow.show({
          body: [badge(item.icon), ...text(t(item.title), t(item.fix)), ...(link ? [link] : [])],
          next: { label: t("welcome.retry"), run: ask },
          other: {
            label: t("welcome.open.macos"),
            run: () => {
              location.href = item.pane;
            },
          },
          skip: later,
        });
      },
    );
  };
  flow.show({
    body: [badge(item.icon), ...text(t(item.title), t(item.ask))],
    next: { label: t(item.go), run: ask },
    skip: later,
  });
}

/** The access to Documents (the work folder) and to Bluetooth, asked in the welcome rather than at the first use. */
export const macosSteps = [FILES, BLE].map((item) => (flow: Steps): void => {
  permission(flow, item);
});
