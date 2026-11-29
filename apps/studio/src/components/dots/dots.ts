// The moves follow the dots of the site header (site/src/assets/ts/dots.ts).
// The dots play one move, then rest for a random pause. A click plays a move
// at once. The moves are the `data-move` rules in `dots.css`.

import "./dots.css";

const MOVES = ["wave", "hop", "jump", "flare", "blink", "squash"];
const SINGLE: ReadonlySet<string> = new Set(["hop", "blink"]);

/** The rest between two moves, in milliseconds. */
const REST_MIN = 2500;
const REST_MAX = 9000;
/** The reader sees the dots before the first move. */
const OPEN_DELAY = 300;

const pick = <T>(items: readonly T[]): T | undefined => items[Math.floor(Math.random() * items.length)];

/** Three brand dots that play `open` once, then a random move after each rest. `signal` stops them. */
export function liveDots(className: string, open: string, signal: AbortSignal): HTMLElement {
  const node = document.createElement("span");
  node.className = `dots live-dots ${className}`;
  node.setAttribute("aria-hidden", "true");
  const items = [document.createElement("i"), document.createElement("i"), document.createElement("i")];
  node.append(...items);
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return node;
  let last = "";
  let timer = 0;
  let playing = false;
  const rest = (): void => {
    timer = window.setTimeout(play, REST_MIN + Math.random() * (REST_MAX - REST_MIN));
  };
  const end = (): void => {
    playing = false;
    delete node.dataset["move"];
    for (const item of items) delete item.dataset["on"];
    if (!signal.aborted) rest();
  };
  function play(first?: string): void {
    // A hidden page skips the move: its timers run late and in bursts.
    if (document.hidden || !node.isConnected) {
      rest();
      return;
    }
    last = first ?? pick(MOVES.filter((move) => move !== last)) ?? "wave";
    if (SINGLE.has(last)) {
      const one = pick(items);
      if (one) one.dataset["on"] = "";
    }
    node.dataset["move"] = last;
    playing = true;
    void Promise.allSettled(node.getAnimations({ subtree: true }).map((run) => run.finished)).then(end);
  }
  node.addEventListener("click", () => {
    if (playing) return;
    clearTimeout(timer);
    play();
  });
  signal.addEventListener("abort", () => {
    clearTimeout(timer);
  });
  timer = window.setTimeout(() => {
    play(open);
  }, OPEN_DELAY);
  return node;
}
