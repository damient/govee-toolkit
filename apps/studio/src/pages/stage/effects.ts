// The effect modules, on the first view of Stage: only the scenes of Stage use them.

import { type Context, effectCard } from "../library/cards.ts";
import { explain } from "../../core/i18n.ts";
import { library } from "../../core/library.ts";
import { listen } from "../../core/events.ts";

/** The cards of the effect modules, or the sentence that says why they did not load. */
export type Effects = HTMLLIElement[] | string;

/** Read the effect modules, and again after each change of the library. `show` takes each answer. */
export function watchEffects(signal: AbortSignal, show: (effects: Effects) => void): void {
  const context: Context = { light: (id) => id, reload: () => { load(); } };
  function load(): void {
    library().then(
      (shelf) => {
        if (!signal.aborted) show(shelf.effects.map((module) => effectCard(module, context)));
      },
      (failure: unknown) => {
        if (!signal.aborted) show(explain(failure));
      },
    );
  }
  const stop = listen((event) => {
    if (event.kind === "changed" && ["library", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}
