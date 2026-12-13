/** `shown` takes the newest answer only. `failed` runs only while no answer is on the screen. */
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
