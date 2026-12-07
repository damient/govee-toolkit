// The lights of a `cues` scene, and what every light of a cue can take. The
// features come from the status of each light, as on Home.

import { type Draw, type Status, status } from "../../../core/control.ts";
import type { Cue, CueSet, Fixture } from "../../../core/stage.ts";

/** What every light of a set of lights takes. A control shows only for a feature of this record. */
export interface Common {
  /** The bounds that every light takes, or `null` when one light has no brightness. */
  range: [number, number] | null;
  color: boolean;
  colorTemp: [number, number] | null;
  /** The zone count, when every light has the same one. */
  segments: number | null;
  gradient: boolean;
  /** The LEDs, when every light has the same count. */
  draw: Draw | null;
  /** The light that lists the scenes, when every light plays scenes and has the same model. */
  scenes: string | null;
}

const overlap = (pairs: ([number, number] | null)[]): [number, number] | null => {
  if (pairs.length === 0 || pairs.some((pair) => pair === null)) return null;
  const low = Math.max(...pairs.map((pair) => pair?.[0] ?? 0));
  const high = Math.min(...pairs.map((pair) => pair?.[1] ?? 0));
  return low <= high ? [low, high] : null;
};

/** The value of `pick` when every item gives the same one, else `null`. */
function same<T, V>(items: T[], pick: (item: T) => V | null, key: (value: V) => string = String): V | null {
  const values = items.map((item) => pick(item));
  const first = values[0] ?? null;
  if (first === null || values.some((value) => value === null || key(value) !== key(first))) return null;
  return first;
}

/** `[id, label]` of each light. */
export const lightNames = (devices: Fixture[]): [string, string][] => devices.map((d) => [d.id, d.name ?? d.sku ?? d.id]);

export class CueLights {
  /** `[device ID, label]` of the lights of the room. */
  readonly room: [string, string][];
  private readonly devices: Fixture[];
  /** `null` for a light that did not answer. A light that is not in the map has not answered yet. */
  private readonly states = new Map<string, Status | null>();

  constructor(devices: Fixture[]) {
    this.devices = devices;
    this.room = lightNames(devices);
  }

  /** Read the status of each light. `done` runs after each answer. */
  load(signal: AbortSignal, done: () => void): void {
    for (const [id] of this.room) {
      void status(id, false, signal)
        .catch(() => null)
        .then((state) => {
          this.states.set(id, state);
          if (!signal.aborted) done();
        });
    }
  }

  ids(): string[] {
    return this.room.map(([id]) => id);
  }

  /** The lights that `cue` sets. */
  of(cue: Cue): string[] {
    return cue.only ?? this.ids();
  }

  /** Every light of `ids` answered. */
  ready(ids: string[]): boolean {
    return ids.every((id) => this.states.has(id));
  }

  /** The lights of `ids` that did not answer. */
  silent(ids: string[]): string[] {
    return ids.filter((id) => this.states.has(id) && this.states.get(id) === null);
  }

  common(ids: string[]): Common {
    const states = ids.map((id) => this.states.get(id) ?? null);
    const known = states.filter((state) => state !== null);
    const all = known.length === ids.length && ids.length > 0;
    const every = (test: (state: Status) => boolean): boolean => all && known.every((state) => test(state));
    const draw = all ? same(known, (state) => state.features.draw, (value) => String(value.cells)) : null;
    const sku = same(ids, (id) => this.devices.find((d) => d.id === id)?.sku ?? null);
    return {
      range: all ? overlap(known.map((state) => state.range)) : null,
      color: every((state) => state.features.color),
      colorTemp: all ? overlap(known.map((state) => state.features.colorTemp)) : null,
      segments: all ? same(known, (state) => state.features.segments) : null,
      gradient: every((state) => state.features.gradient && state.features.segments !== null),
      draw,
      scenes: sku !== null && every((state) => state.features.scene) ? (ids[0] ?? null) : null,
    };
  }
}

const within = (value: number | undefined, bounds: [number, number] | null): boolean =>
  value === undefined || (bounds !== null && value >= bounds[0] && value <= bounds[1]);

/** `set` without the values that a light of `common` does not take. A set that loses every value turns the lights on. */
export function prune(set: CueSet, common: Common): CueSet {
  const out = { ...set };
  if (!within(out.brightness, common.range)) delete out.brightness;
  if (!common.color) delete out.color;
  if (!within(out.color_temp, common.colorTemp)) delete out.color_temp;
  if (out.draw !== undefined && out.draw.length !== common.draw?.cells) delete out.draw;
  const segment = out.segment;
  if (segment !== undefined && ("colors" in segment ? segment.colors.length !== common.segments : common.segments === null)) delete out.segment;
  if (common.scenes === null) {
    delete out.scene;
    delete out.hue;
  }
  if (!common.gradient) delete out.gradient;
  return Object.keys(out).length > 0 ? out : { power: true };
}
