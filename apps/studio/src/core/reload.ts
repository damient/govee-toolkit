/**
 * A read that a page runs again at each event that changes its data. `shown` takes the newest answer only: an answer
 * that comes after a newer call, or after `signal`, is dropped. `failed` runs while no answer is on the screen: after
 * one, a failed read keeps it, and the next event reads again.
 */
export function reloader<T>(read: () => Promise<T>, signal: AbortSignal, shown: (value: T) => void, failed: (failure: unknown) => void): () => void {
  let turn = 0;
  let loaded = false;
  return () => {
    const mine = ++turn;
    read().then(
      (value) => {
        if (mine !== turn || signal.aborted) return;
        loaded = true;
        shown(value);
      },
      (failure: unknown) => {
        if (mine === turn && !signal.aborted && !loaded) failed(failure);
      },
    );
  };
}
