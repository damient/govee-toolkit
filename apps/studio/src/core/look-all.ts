// One color or one white for many lights.

import { type Change, type Status, apply } from "./control.ts";
import { type Shown, lookFields, shownAfter, shownOf } from "./shown.ts";
import { clamp } from "./math.ts";

const WHITE = "#ffffff";

export type Look = { color: string } | { kelvin: number };

/** A light that answers. `drawn`: it shows a drawing. */
export interface Lit {
  state: Status;
  drawn: boolean;
}

/** What `state` takes for `look`, or `null` when the light has no such look. */
function aim(state: Status, look: Look): Look | null {
  const { color, colorTemp } = state.features;
  if ("color" in look) return color ? look : null;
  if (colorTemp !== null) return { kelvin: clamp(look.kelvin, colorTemp) };
  return color ? { color: WHITE } : null;
}

/** Whether a light takes a color or a white. */
export const takesLook = (state: Status | null): boolean => state !== null && (state.features.color || state.features.colorTemp !== null);

/** The fields of the status after a look that the light took. */
export function lookStatus(look: Look): Partial<Status> {
  const shown = shownAfter(look);
  return { ...("color" in look ? { color: look.color, kelvin: 0 } : look), ...(shown === undefined ? {} : lookFields(shown)), drawing: null };
}

export interface Target<T> {
  id: (item: T) => string;
  /** `null` leaves the light out: it would cost a scan. */
  state: (item: T) => Status | null;
  took: (item: T, look: Look) => void;
  /** The light does not answer now. */
  gone: (item: T) => void;
  failed: (item: T, message: string | null) => void;
}

/** The lights that take one value share one request. A light that is off turns on in the same request. */
export async function lookAll<T>(items: T[], look: Look, target: Target<T>): Promise<void> {
  const groups = new Map<string, { change: Look; members: T[]; wake: boolean }>();
  for (const item of items) {
    const state = target.state(item);
    const change = state === null ? null : aim(state, look);
    if (change !== null) {
      const key = JSON.stringify(change);
      const group = groups.get(key) ?? { change, members: [], wake: false };
      group.members.push(item);
      group.wake ||= state?.on === false;
      groups.set(key, group);
    }
  }
  await Promise.all(
    [...groups.values()].map(async ({ change, members, wake }) => {
      const sent: Change = wake ? { ...change, power: true } : change;
      const answers = await apply(members.map((item) => target.id(item)), sent);
      for (const item of members) {
        const answer = answers.find((one) => one.id === target.id(item));
        if (answer?.ok === true) target.took(item, change);
        else if (answer?.offline === true) target.gone(item);
        else target.failed(item, answer?.error ?? null);
      }
    }),
  );
}

/** The look that every light that is on shows, or `null` when they differ. */
export function commonLook(lights: Lit[]): Shown | null {
  const shown = lights.filter(({ state }) => state.on === true).map(({ state, drawn }) => shownOf(state, drawn));
  const [first] = shown;
  return first !== undefined && shown.every((look) => JSON.stringify(look) === JSON.stringify(first)) ? first : null;
}

/** From the lowest to the highest white of the lights. */
export function whiteBounds(lights: Lit[]): [number, number] | null {
  const ranges = lights.flatMap(({ state }) => (state.features.colorTemp === null ? [] : [state.features.colorTemp]));
  if (ranges.length === 0) return null;
  return [Math.min(...ranges.map(([low]) => low)), Math.max(...ranges.map(([, high]) => high))];
}
