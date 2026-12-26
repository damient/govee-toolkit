export type Json = Record<string, unknown>;

export const isObject = (value: unknown): value is Json => typeof value === "object" && value !== null && !Array.isArray(value);

/** An empty list for a value that is not a list. An item that is not an object stays out. */
export function objects(value: unknown): Json[] {
  return Array.isArray(value) ? value.filter((item) => isObject(item)) : [];
}

export const text = (value: unknown): string | null => (typeof value === "string" ? value : null);

export const number = (value: unknown): number | null => (typeof value === "number" ? value : null);
