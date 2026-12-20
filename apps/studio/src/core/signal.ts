/**
 * A signal that aborts when one of `signals` aborts.
 *
 * `AbortSignal.any` needs WebKit 17.4: the web view of macOS before 14.4 does not have it.
 */
export function anySignal(signals: AbortSignal[]): AbortSignal {
  if (typeof AbortSignal.any === "function") return AbortSignal.any(signals);
  const controller = new AbortController();
  for (const signal of signals) {
    if (signal.aborted) {
      controller.abort(signal.reason);
      break;
    }
    signal.addEventListener("abort", () => {
      controller.abort(signal.reason);
    }, {
      once: true,
      signal: controller.signal,
    });
  }
  return controller.signal;
}
