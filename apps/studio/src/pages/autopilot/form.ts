// The form of a program: the main fields and the lists of scenes and schedules.

import { type NewProgram, type Program, type RandomScene, type Schedule, type TimedScene } from "../../core/autopilot.ts";
import { type Key, t } from "../../core/i18n.ts";
import { TRANSITION_MAX } from "../../core/prefs.ts";
import { NAME_MAX } from "../../core/basic-scenes.ts";
import type { Room } from "../../core/api.ts";
import type { Targets } from "../remote/targets.ts";
import { element } from "../../core/dom.ts";
import { help } from "../../components/help/help.ts";
import { choices } from "./labels.ts";
import { type Played, randomRow, scheduleRow, section, timedRow } from "./rows.ts";

function field(label: Key, control: HTMLElement, hint?: Key): HTMLLabelElement {
  const wrap = element("label", "autopilot-field");
  const head = element("span", "autopilot-label", t(label));
  if (hint !== undefined) head.append(help(t(hint)));
  wrap.append(head, control);
  return wrap;
}

function select(options: { value: string; name: string }[], value: string): HTMLSelectElement {
  const node = element("select", "autopilot-select");
  for (const item of options) node.add(new Option(item.name, item.value));
  node.value = value;
  return node;
}

/** A blank program in the first room, on the first basic scene. */
export function blank(rooms: Room[], known: Targets): NewProgram {
  return { name: "", room: rooms[0]?.id ?? "", base: known.basic[0]?.id ?? "", transition_ms: 1000, random: [], timed: [], schedules: [] };
}

type Main = Pick<NewProgram, "name" | "room" | "base" | "transition_ms">;

/** The name, the room, the base scene and the transition. */
function mainFields(start: Main, rooms: Room[], known: Targets): { node: HTMLElement; read(): Main | null } {
  const name = element("input", "autopilot-input");
  name.maxLength = NAME_MAX;
  name.value = start.name;
  name.autofocus = true;
  const room = select(
    rooms.map((item) => ({ value: item.id, name: item.name })),
    start.room,
  );
  const base = select(
    known.basic.map((item) => ({ value: item.id, name: item.name })),
    start.base,
  );
  const transition = element("input", "autopilot-input");
  transition.type = "number";
  transition.min = "0";
  transition.max = String(TRANSITION_MAX / 1000);
  transition.step = "0.1";
  transition.value = String(start.transition_ms / 1000);
  const node = element("div", "autopilot-main");
  node.append(
    field("autopilot.form.name", name),
    field("autopilot.form.room", room),
    field("autopilot.form.base", base, "autopilot.form.base.help"),
    field("autopilot.form.transition", transition, "autopilot.form.transition.help"),
  );
  return {
    node,
    read: () => {
      const ms = Math.round(Number(transition.value) * 1000);
      const valid = name.value.trim() !== "" && room.value !== "" && base.value !== "" && ms >= 0 && ms <= TRANSITION_MAX;
      return valid ? { name: name.value.trim(), room: room.value, base: base.value, transition_ms: ms } : null;
    },
  };
}

export interface Form {
  node: HTMLElement;
  /** The program, or `null` while a field is not valid. */
  read(): NewProgram | null;
}

/** `play` plays one scene of the form, to test it. */
export function programForm(start: NewProgram | Program, rooms: Room[], known: Targets, play: (scene: Played) => void): Form {
  const list = choices(known);
  const first = list[0]?.scene;
  const node = element("div", "autopilot-form");
  const main = mainFields(start, rooms, known);
  const random = section<RandomScene>(
    "autopilot.random",
    "autopilot.random.help",
    start.random,
    () => (first === undefined ? null : { scene: first, min_s: 900, max_s: 1800, duration_s: 300, weight: 1 }),
    (item) => randomRow(list, item),
    play,
  );
  const timed = section<TimedScene>(
    "autopilot.timed",
    "autopilot.timed.help",
    start.timed,
    () => (first === undefined ? null : { scene: first, at_s: 3600, duration_s: 600 }),
    (item) => timedRow(list, item),
    play,
  );
  const schedules = section<Schedule>("autopilot.schedules", "autopilot.schedules.help", start.schedules, () => ({ days: ["fri", "sat"], start: "19:00" }), scheduleRow);
  node.append(main.node, schedules.node, random.node, timed.node);
  const read = (): NewProgram | null => {
    const [fields, randoms, times, plans] = [main.read(), random.read(), timed.read(), schedules.read()];
    if (fields === null || randoms === null || times === null || plans === null) return null;
    return { ...fields, random: randoms, timed: times, schedules: plans };
  };
  return { node, read };
}
