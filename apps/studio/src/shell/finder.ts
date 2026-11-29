import type { Key } from "../core/i18n.ts";
import { dialogAnswer, scan } from "../core/api.ts";

export type Searched = { count: number } | { failure: unknown };

/** When the first scan finds nothing, show `answer` until the dialog of the system closes, then scan once again. */
export function finder(signal: AbortSignal, wait: (body: Key) => void, answer: Key, done: (result: Searched) => void): () => void {
  const attempt = (first: boolean): void => {
    const settle = (result: Searched): void => {
      if (!first || ("count" in result && result.count > 0)) {
        done(result);
        return;
      }
      wait(answer);
      void dialogAnswer(signal).then((answered) => {
        if (signal.aborted) return;
        if (!answered) {
          done(result);
          return;
        }
        wait("setup.scanning");
        attempt(false);
      });
    };
    scan().then(
      ({ length: count }) => {
        settle({ count });
      },
      (failure: unknown) => {
        settle({ failure });
      },
    );
  };
  return () => {
    wait("setup.scanning");
    attempt(true);
  };
}
