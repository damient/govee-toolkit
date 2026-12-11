// The lists of the form of a program: the random scenes, the timed scenes and the schedules.

import { type Day, DAYS, type ProgramScene, type RandomScene, type Schedule, type TimedScene } from "../../core/autopilot.ts";
import { type Key, t } from "../../core/i18n.ts";
import { PLAY, PLUS, TRASH } from "../../components/icon/icon.ts";
import { ask } from "../../components/modal/modal.ts";
import { button, iconButton } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { help } from "../../components/help/help.ts";
import { type Choice, dayName, hoursOf, keyOf, secondsOf } from "./labels.ts";

type Choices = Choice[];

/** A scene to play from the page. `duration_s` is absent for a Stage scene, which plays for its own length. */
export interface Played {
  scene: ProgramScene;
  duration_s?: number;
}

function played(scene: ProgramScene | null, duration: number | null): Played | null {
  if (scene === null) return null;
  return duration === null || duration === 0 ? { scene } : { scene, duration_s: duration };
}

interface Row<T> {
  node: HTMLElement;
  /** `null` while a field is not valid. */
  read(): T | null;
  /** The scene of a row of scenes, with its length. Such a row gets Play, and its Remove asks first. */
  scene?: () => Played | null;
}

export interface Section<T> {
  node: HTMLElement;
  read(): T[] | null;
}

function small(label: Key, control: HTMLElement, hint?: Key): HTMLLabelElement {
  const wrap = element("label", "autopilot-small");
  const head = element("span", "autopilot-label", t(label));
  if (hint !== undefined) head.append(help(t(hint)));
  wrap.append(head, control);
  return wrap;
}

function number(value: number, min: number, max: number): HTMLInputElement {
  const input = element("input", "autopilot-input");
  input.type = "number";
  input.min = String(min);
  input.max = String(max);
  input.step = "1";
  input.value = String(value);
  return input;
}

/** A whole number in the bounds of the field, or `null`. */
function whole(input: HTMLInputElement): number | null {
  const value = Number(input.value);
  const valid = input.value !== "" && Number.isInteger(value) && value >= Number(input.min) && value <= Number(input.max);
  input.setAttribute("aria-invalid", String(!valid));
  return valid ? value : null;
}

function sceneSelect(list: Choices, scene: ProgramScene): HTMLSelectElement {
  const select = element("select", "autopilot-select");
  for (const item of list) select.add(new Option(item.name, item.key));
  select.value = keyOf(scene);
  return select;
}

const pickedOf = (list: Choices, select: HTMLSelectElement): ProgramScene | null => list.find((item) => item.key === select.value)?.scene ?? null;

/**
 * The minutes of a basic scene, read in seconds. A Stage scene plays for its own length: the field hides and
 * reads 0.
 */
function length(list: Choices, select: HTMLSelectElement, seconds: number | undefined, hint?: Key): { node: HTMLElement; read(): number | null } {
  const input = number(Math.max(1, Math.round((seconds ?? 300) / 60)), 1, 1440);
  const node = small("autopilot.row.for", input, hint);
  const refresh = (): void => {
    node.hidden = pickedOf(list, select)?.kind !== "basic";
  };
  select.addEventListener("change", refresh);
  refresh();
  return {
    node,
    read: () => {
      if (node.hidden === true) return 0;
      const minutes = whole(input);
      return minutes === null ? null : minutes * 60;
    },
  };
}

export function randomRow(list: Choices, item: RandomScene): Row<RandomScene> {
  const node = element("div", "autopilot-row autopilot-fixed");
  const select = sceneSelect(list, item.scene);
  const min = number(Math.round(item.min_s / 60), 1, 1440);
  const max = number(Math.round(item.max_s / 60), 1, 1440);
  const weight = number(item.weight, 1, 100);
  const play = length(list, select, item.duration_s, "autopilot.row.for.help");
  node.append(
    small("autopilot.row.scene", select),
    small("autopilot.row.min", min, "autopilot.row.min.help"),
    small("autopilot.row.max", max, "autopilot.row.max.help"),
    play.node,
    small("autopilot.row.weight", weight, "autopilot.row.weight.help"),
  );
  return {
    node,
    scene: () => played(pickedOf(list, select), play.read()),
    read: () => {
      const [scene, low, high, chance, duration] = [pickedOf(list, select), whole(min), whole(max), whole(weight), play.read()];
      if (scene === null || low === null || high === null || chance === null || duration === null || high < low) return null;
      return { scene, min_s: low * 60, max_s: high * 60, weight: chance, ...(duration === 0 ? {} : { duration_s: duration }) };
    },
  };
}

export function timedRow(list: Choices, item: TimedScene): Row<TimedScene> {
  const node = element("div", "autopilot-row autopilot-fixed");
  const select = sceneSelect(list, item.scene);
  const at = element("input", "autopilot-input");
  at.type = "time";
  at.value = hoursOf(item.at_s);
  const play = length(list, select, item.duration_s);
  node.append(small("autopilot.row.scene", select), small("autopilot.row.at", at), play.node);
  return {
    node,
    scene: () => played(pickedOf(list, select), play.read()),
    read: () => {
      const [scene, seconds, duration] = [pickedOf(list, select), secondsOf(at.value), play.read()];
      at.setAttribute("aria-invalid", String(seconds === null));
      if (scene === null || seconds === null || duration === null) return null;
      return { scene, at_s: seconds, ...(duration === 0 ? {} : { duration_s: duration }) };
    },
  };
}

function dayToggle(day: Day, on: boolean): HTMLButtonElement {
  const toggle = element("button", "autopilot-day", dayName(day));
  toggle.type = "button";
  toggle.setAttribute("aria-pressed", String(on));
  toggle.addEventListener("click", () => {
    toggle.setAttribute("aria-pressed", String(toggle.getAttribute("aria-pressed") !== "true"));
    toggle.dispatchEvent(new Event("input", { bubbles: true }));
  });
  return toggle;
}

export function scheduleRow(item: Schedule): Row<Schedule> {
  const node = element("div", "autopilot-row autopilot-fixed");
  const days = element("div", "autopilot-days");
  const toggles = DAYS.map((day) => dayToggle(day, item.days.includes(day)));
  days.append(...toggles);
  const start = element("input", "autopilot-input");
  start.type = "time";
  start.value = item.start;
  const end = element("input", "autopilot-input");
  end.type = "time";
  end.value = item.end ?? "";
  node.append(days, small("autopilot.row.start", start), small("autopilot.row.end", end));
  return {
    node,
    read: () => {
      const picked = DAYS.filter((_, index) => toggles[index]?.getAttribute("aria-pressed") === "true");
      const valid = start.value !== "" && picked.length > 0 && end.value !== start.value;
      start.setAttribute("aria-invalid", String(start.value === ""));
      if (!valid) return null;
      return { days: picked, start: start.value, ...(end.value === "" ? {} : { end: end.value }) };
    },
  };
}

function confirmRemove(): Promise<boolean> {
  return ask({
    icon: TRASH,
    title: t("autopilot.row.remove.title"),
    body: t("autopilot.row.remove.body"),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("autopilot.row.remove"), value: true, primary: true },
    ],
  });
}

function playButton(scene: () => Played | null, play: (scene: Played) => void): HTMLButtonElement {
  const node = iconButton(PLAY, t("autopilot.row.play"), { round: true });
  node.classList.add("autopilot-play");
  node.addEventListener("click", () => {
    const picked = scene();
    if (picked !== null) play(picked);
  });
  return node;
}

/** A title with its help and an Add button, then one row per item. `play` gives a row of scenes its Play button. */
export function section<T>(heading: Key, hint: Key, start: T[], fresh: () => T | null, row: (item: T) => Row<T>, play?: (scene: Played) => void): Section<T> {
  const node = element("section", "autopilot-section");
  const head = element("div", "autopilot-section-head");
  const add = button(t("autopilot.row.add"), { before: PLUS });
  head.append(element("h3", "autopilot-section-title", t(heading)), help(t(hint)), add);
  const rows: Row<T>[] = [];
  const list = element("div", "autopilot-rows");
  const append = (item: T): void => {
    const built = row(item);
    const remove = iconButton(TRASH, t("autopilot.row.remove"));
    const drop = (): void => {
      rows.splice(rows.indexOf(built), 1);
      built.node.remove();
      list.dispatchEvent(new Event("input", { bubbles: true }));
    };
    remove.addEventListener("click", () => {
      if (built.scene === undefined) drop();
      else void confirmRemove().then((yes) => {
        if (yes) drop();
      });
    });
    built.node.append(remove);
    if (built.scene !== undefined && play !== undefined) built.node.append(playButton(built.scene, play));
    rows.push(built);
    list.append(built.node);
  };
  for (const item of start) append(item);
  add.addEventListener("click", () => {
    const item = fresh();
    if (item !== null) append(item);
    list.dispatchEvent(new Event("input", { bubbles: true }));
  });
  node.append(head, list);
  return {
    node,
    read: () => {
      const read = rows.map((item) => item.read());
      return read.every((item) => item !== null) ? read.filter((item) => item !== null) : null;
    },
  };
}
