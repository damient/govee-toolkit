import { type Context, effectCard } from "../library/cards.ts";
import { explain } from "../../core/i18n.ts";
import { type Library, library } from "../../core/library.ts";
import { listen } from "../../core/events.ts";
import { reloader } from "../../core/reload.ts";

/** The cards of the effect modules, or the sentence that says why they did not load. */
export type Effects = HTMLLIElement[] | string;

/** Reads the library again after each change of it. `show` gets the library too, for the scenes, or `null` on a failure. */
export function watchEffects(first: Library | { failure: unknown }, signal: AbortSignal, show: (effects: Effects, shelf: Library | null) => void): void {
  const context: Context = { light: (id) => id, reload: () => { load(); } };
  const take = (shelf: Library): void => {
    show(
      shelf.effects.map((module) => effectCard(module, context)),
      shelf,
    );
  };
  const fail = (failure: unknown): void => {
    show(explain(failure), null);
  };
  const load = reloader(library, signal, take, fail);
  const stop = listen((event) => {
    if (event.kind === "changed" && ["library", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  if ("failure" in first) fail(first.failure);
  else take(first);
}
