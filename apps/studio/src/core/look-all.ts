import { type Status, type Target, applyEach } from "./control.ts";
import { type Shown, lookFields, shownAfter, shownOf } from "./shown.ts";
import { clamp } from "./math.ts";

const WHITE = "#ffffff";

export type Look = { color: string } | { kelvin: number };

export interface Lit {
  state: Status;
  drawn: boolean;
}

function aim(state: Status, look: Look): Look | null {
  const { color, colorTemp } = state.features;
  if ("color" in look) return color ? look : null;
  if (colorTemp !== null) return { kelvin: clamp(look.kelvin, colorTemp) };
  return color ? { color: WHITE } : null;
}

export const takesLook = (state: Status | null): boolean => state !== null && (state.features.color || state.features.colorTemp !== null);

export function lookStatus(look: Look): Partial<Status> {
  const shown = shownAfter(look);
  return { ...("color" in look ? { color: look.color, kelvin: 0 } : look), ...(shown === undefined ? {} : lookFields(shown)), drawing: null };
}

export interface LookTarget<T> extends Target<T, Look> {
  /** `null` leaves the light out: it would cost a scan. */
  state: (item: T) => Status | null;
}

/** A light that is off turns on in the same request. */
export function lookAll<T>(items: T[], look: Look, target: LookTarget<T>): Promise<void> {
  const changeOf = (item: T): Look | null => {
    const state = target.state(item);
    return state === null ? null : aim(state, look);
  };
  return applyEach(items, changeOf, target, (members) => (members.some((item) => target.state(item)?.on === false) ? { power: true } : {}));
}

export function commonLook(lights: Lit[]): Shown | null {
  const shown = lights.filter(({ state }) => state.on === true).map(({ state, drawn }) => shownOf(state, drawn));
  const [first] = shown;
  return first !== undefined && shown.every((look) => JSON.stringify(look) === JSON.stringify(first)) ? first : null;
}

export function whiteBounds(lights: Lit[]): [number, number] | null {
  const ranges = lights.flatMap(({ state }) => (state.features.colorTemp === null ? [] : [state.features.colorTemp]));
  if (ranges.length === 0) return null;
  return [Math.min(...ranges.map(([low]) => low)), Math.max(...ranges.map(([, high]) => high))];
}
