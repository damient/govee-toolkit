// The effect modules, on the first view of Stage: only the scenes of Stage use them.

import "../library/library.css";
import { type Context, effectCard } from "../library/cards.ts";
import { element } from "../../core/dom.ts";
import { explain, t } from "../../core/i18n.ts";
import { grid } from "../library/grid.ts";
import { library } from "../../core/library.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";

/** The heading and the cards of the effect modules. The section reads them again after a change of the library. */
export function effectSection(signal: AbortSignal): HTMLElement[] {
  const body = element("div", "");
  body.append(loading({ block: true }));
  const context: Context = { light: (id) => id, reload: () => { load(); } };
  function load(): void {
    library().then(
      (shelf) => {
        if (signal.aborted) return;
        const cards = shelf.effects.map((module) => effectCard(module, context));
        body.replaceChildren(cards.length === 0 ? element("p", "library-none", t("library.none")) : grid(cards)[0]);
      },
      (failure: unknown) => {
        if (!signal.aborted) body.replaceChildren(element("p", "library-none", explain(failure)));
      },
    );
  }
  const stop = listen((event) => {
    if (event.kind === "changed" && ["library", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
  return [element("h2", "stage-index-heading", t("library.effects")), body];
}
