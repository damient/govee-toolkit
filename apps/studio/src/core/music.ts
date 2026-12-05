import { language } from "./i18n.ts";

/** One effect of `features.music.effects`. */
export interface MusicEffect {
  /** The value that `Change.music.effect` takes. */
  code: number;
  /** The id of the library, or `null` for a model that no table names. */
  effect: string | null;
  /** By language code, or `null` with no `effect`. */
  names: Record<string, string> | null;
}

/** What the `music` entry of the light takes. */
export interface MusicFeatures {
  /** In the order of the phone controller. Empty when the light lists none. */
  effects: MusicEffect[];
  /** The bounds of `Change.music.sensitivity`, or `null` without the argument. */
  sensitivity: [number, number] | null;
  /** `Change.music.color` works. */
  color: boolean;
}

/** The `music` field of `POST /api/apply`. */
export interface MusicChange {
  effect: number;
  sensitivity?: number;
  /** `#RRGGBB`. Missing: the light picks the colors. */
  color?: string;
}

const isPair = (value: unknown): value is [number, number] =>
  Array.isArray(value) && value.length === 2 && value.every((item) => typeof item === "number");

function names(value: unknown): Record<string, string> | null {
  if (typeof value !== "object" || value === null) return null;
  const entries = Object.entries(value).filter((pair): pair is [string, string] => typeof pair[1] === "string");
  return entries.length > 0 ? Object.fromEntries(entries) : null;
}

function readEffect(value: unknown): MusicEffect | null {
  if (typeof value !== "object" || value === null || !("code" in value) || typeof value.code !== "number") return null;
  const id = "effect" in value && typeof value.effect === "string" ? value.effect : null;
  return { code: value.code, effect: id, names: "names" in value ? names(value.names) : null };
}

/** `null` without a `music` entry, or when the light lists no effect. */
export function musicFeatures(value: unknown): MusicFeatures | null {
  if (typeof value !== "object" || value === null) return null;
  const list = "effects" in value && Array.isArray(value.effects) ? value.effects : [];
  const effects = list.flatMap((item: unknown) => readEffect(item) ?? []);
  if (effects.length === 0) return null;
  return {
    effects,
    sensitivity: "sensitivity" in value && isPair(value.sensitivity) ? value.sensitivity : null,
    color: "color" in value && value.color === true,
  };
}

/** The name in the language of the page, else in English. `null` for an effect with no name. */
export function effectName(effect: MusicEffect): string | null {
  return effect.names?.[language()] ?? effect.names?.["en"] ?? null;
}
