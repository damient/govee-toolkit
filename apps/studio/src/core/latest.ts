/**
 * Some lights drop the last command of a burst of brightness commands 35 ms
 * apart in silence, and take every command at 50 ms. This value doubles that.
 * A live path must not go through `latest()`.
 */
const GAP_MS = 100;

/** Two starts `GAP_MS` apart at least. A later call replaces the call that waits, and an error drops it. */
export function latest<T>(run: (value: T) => Promise<void>, failed: (error: unknown) => void): (value: T) => void {
  let busy = false;
  let waiting: { value: T } | null = null;
  const next = (): void => {
    busy = false;
    const value = waiting;
    waiting = null;
    if (value !== null) go(value.value);
  };
  const go = (value: T): void => {
    if (busy) {
      waiting = { value };
      return;
    }
    busy = true;
    const start = performance.now();
    run(value).then(
      () => {
        setTimeout(next, Math.max(0, GAP_MS - (performance.now() - start)));
      },
      (error: unknown) => {
        busy = false;
        waiting = null;
        failed(error);
      },
    );
  };
  return go;
}
