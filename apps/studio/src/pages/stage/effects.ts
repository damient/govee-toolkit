// The effect modules, on the first view of Stage: only the scenes of Stage use them.

import { type Context, effectCard } from "../library/cards.ts";
import { explain } from "../../core/i18n.ts";
import { type Library, library } from "../../core/library.ts";
import { listen } from "../../core/events.ts";

/** The cards of the effect modules, or the sentence that says why they did not load. */
export type Effects = HTMLLIElement[] | string;

/** Show the effect modules of `first`, then read them again after each change of the library. `show` takes each answer. */
export function watchEffects(first: Library | { failure: unknown }, signal: AbortSignal, show: (effects: Effects) => void): void {
  const context: Context = { light: (id) => id, reload: () => { load(); } };
  const take = (shelf: Library): void => {
    if (!signal.aborted) show(shelf.effects.map((module) => effectCard(module, context)));
  };
  const fail = (failure: unknown): void => {
    if (!signal.aborted) show(explain(failure));
  };
  function load(): void {
    library().then(take, fail);
  }
  const stop = listen((event) => {
    if (event.kind === "changed" && ["library", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  if ("failure" in first) fail(first.failure);
  else take(first);
}
