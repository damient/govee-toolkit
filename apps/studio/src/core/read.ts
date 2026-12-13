// Guards that read a JSON answer of the server.

export type Body = Record<string, unknown>;
export type Field = (key: string) => unknown;

export const isObject = (value: unknown): value is Body => typeof value === "object" && value !== null && !Array.isArray(value);

/** An array as it is, anything else as `[]`. */
export const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

/** The strings of an array. The other items drop out. */
export const strings = (value: unknown): string[] => list(value).filter((item): item is string => typeof item === "string");

export const fieldsOf = (value: unknown): Field | null =>
  typeof value === "object" && value !== null ? (key: string): unknown => Reflect.get(value, key) : null;

export function oneOf<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return allowed.find((item) => item === value) ?? fallback;
}

export const numberOr = (value: unknown, fallback: number): number => (typeof value === "number" && Number.isFinite(value) ? value : fallback);
export const stringOr = (value: unknown, fallback: string | null): string | null => (typeof value === "string" ? value : fallback);
