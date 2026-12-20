/** The scale after a wheel step of `deltaY`, between the bounds of `range`. */
export const wheelScale = (k: number, deltaY: number, range: readonly [number, number]): number => clamp(k * Math.exp(-deltaY * 0.0015), range);

/** The offset that keeps the point `at` in place when the scale goes from `k` to `next`. */
export const zoomAbout = (at: number, offset: number, k: number, next: number): number => at - ((at - offset) * next) / k;

export function clamp(value: number, [low, high]: readonly [number, number]): number {
  return Math.min(high, Math.max(low, value));
}
