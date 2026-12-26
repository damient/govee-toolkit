import type { Room } from "../../core/api.ts";
import { loading } from "../../components/loading/loading.ts";
import { t } from "../../core/i18n.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
import { BOOKMARK_ADD, FADE, PALETTE, POWER, REFRESH, icon } from "../../components/icon/icon.ts";
import { brightness, dismiss, search, slide, toolButton } from "./tools.ts";
import { seg } from "../../components/seg/seg.ts";
import { button as textButton } from "../../components/button/button.ts";
import { TRANSITION_MAX, saveTransition, transition } from "../../core/prefs.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { element } from "../../core/dom.ts";
import { unpop } from "../../components/popover/popover.ts";

/** The value of the "All" tab. A room ID is never empty. */
export const ALL = "";

export interface Bar {
  node: HTMLElement;
  /** Show the action of the power button. `null` disables it. */
  show(action: Action): void;
  /** Whether a light shown takes a color. `false` disables the color button. */
  colors(on: boolean): void;
  /** Show the wait of the power button. */
  busy(on: boolean): void;
}

/** `off` turns off the lights shown, `on` turns them back on, `all` turns on every light shown that answers. */
export type Action = "off" | "on" | "all" | null;

export interface BarOptions {
  rooms: Room[];
  room: string;
  /** A new tab or a new search. */
  pick(room: string, query: string): void;
  /** A click on the power button. */
  power(): void;
  /** Settles when every light has answered. */
  refresh(): Promise<void>;
  /** The start value of the slider, in percent. */
  level(): number;
  dim(percent: number): void;
  /** A click on the color button. `anchor` is the button, and a second click closes its bubble. */
  color(anchor: HTMLElement): void;
  /** A click on the scene button: save the lights shown. `anchor` is the button. */
  save(anchor: HTMLElement): void;
}

function roomPicker(rooms: Room[], current: string, pick: (room: string) => void): HTMLElement {
  const wrap = element("div", "home-rooms");
  const group = seg({
    label: t("home.rooms"),
    choices: [{ id: ALL, name: t("home.all") }, ...rooms].map((room) => ({ value: room.id, label: room.name })),
    value: current,
    change: pick,
  });
  wrap.append(group.node);
  return wrap;
}

function powerButton(click: () => void): { button: HTMLButtonElement; set: (action: Action) => void } {
  const button = element("button", "home-power");
  button.type = "button";
  button.append(icon(POWER));
  button.addEventListener("click", click);
  const tip = tooltip(button, t("home.power.off"));
  const set = (action: Action): void => {
    const label = t(action === "on" ? "home.power.on" : action === "all" ? "home.power.all" : "home.power.off");
    button.disabled = action === null;
    // Cyan while it turns lights off: some of them are on.
    button.setAttribute("aria-pressed", String(action === "off"));
    button.setAttribute("aria-label", label);
    tip(label);
  };
  return { button, set };
}

function refreshButton(refresh: () => Promise<void>): HTMLButtonElement {
  const button = toolButton(REFRESH, t("home.tool.refresh"));
  button.addEventListener("click", () => {
    button.disabled = true;
    button.classList.add("spin");
    void refresh().finally(() => {
      button.disabled = false;
      button.classList.remove("spin");
    });
  });
  return button;
}

function saveButton(save: (anchor: HTMLElement) => void): HTMLButtonElement {
  const button = toolButton(BOOKMARK_ADD, t("home.tool.save"));
  button.setAttribute("aria-haspopup", "dialog");
  button.setAttribute("aria-expanded", "false");
  button.addEventListener("click", () => {
    if (!unpop(button)) save(button);
  });
  return button;
}

function colorButton(open: (anchor: HTMLElement) => void): HTMLButtonElement {
  const button = toolButton(PALETTE, t("panel.tab.color"));
  button.setAttribute("aria-expanded", "false");
  button.disabled = true;
  button.addEventListener("click", () => {
    open(button);
  });
  return button;
}

/** A phone shows the tools in a list under this button. */
function optionsButton(end: HTMLElement): HTMLButtonElement {
  const node = textButton(t("home.options"));
  node.classList.add("home-more");
  node.setAttribute("aria-expanded", "false");
  let stop: (() => void) | null = null;
  const open = (on: boolean): void => {
    end.classList.toggle("open", on);
    node.setAttribute("aria-expanded", String(on));
    stop?.();
    stop = on ? dismiss(end, () => { open(false); }) : null;
  };
  node.addEventListener("click", () => {
    open(!end.classList.contains("open"));
  });
  return node;
}

function transitionSlide(): HTMLElement {
  return slide({
    icon: FADE,
    label: t("home.tool.transition"),
    min: 0,
    max: TRANSITION_MAX,
    step: 1000,
    read: transition,
    text: (ms) => (ms === 0 ? t("home.transition.none") : t("home.transition.seconds", { n: String(ms / 1000) })),
    change: (ms) => {
      saveTransition(ms).catch((failure: unknown) => {
        faultToast(failure, t("home.tool.transition"));
      });
    },
  });
}

function toolRow(options: BarOptions, find: HTMLElement, palette: HTMLElement): HTMLElement {
  const tools = element("div", "home-tools");
  tools.append(
    find,
    saveButton((anchor) => {
      options.save(anchor);
    }),
    transitionSlide(),
    palette,
    brightness(
      () => options.level(),
      (percent) => {
        options.dim(percent);
      },
    ),
    refreshButton(() => options.refresh()),
  );
  return tools;
}

export function bar(options: BarOptions): Bar {
  let room = options.room;
  let query = "";
  let action: Action = null;
  const { button, set } = powerButton(() => {
    options.power();
  });
  set(null);
  const palette = colorButton((anchor) => {
    options.color(anchor);
  });
  const end = element("div", "home-end");
  const find = search((value) => {
    query = value;
    options.pick(room, query);
  });
  const tools = toolRow(options, find, palette);
  end.append(optionsButton(end), tools, button);
  const pick = (value: string): void => {
    room = value;
    options.pick(room, query);
  };
  const node = element("div", "home-bar");
  node.append(options.rooms.length > 0 ? roomPicker(options.rooms, room, pick) : element("span", ""), end);
  return {
    node,
    show(next) {
      action = next;
      set(next);
    },
    colors(on) {
      palette.disabled = !on;
    },
    busy(on) {
      button.replaceChildren(on ? loading({ size: "s" }) : icon(POWER));
      if (on) button.disabled = true;
      else set(action);
    },
  };
}
