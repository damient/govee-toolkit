import { type Grid, loadGrids } from "../../core/pads.ts";
import { explain } from "../../core/i18n.ts";
import { linkCard } from "../library/cards.ts";
import { listen } from "../../core/events.ts";
import { padsHref } from "../pads/paths.ts";
import { pageIcon } from "../../components/icon/pages.ts";
import { reloader } from "../../core/reload.ts";

/** The cards of the pad grids, or the sentence that says why they did not load. */
export type Pads = HTMLLIElement[] | string;

function cards(grids: Grid[]): HTMLLIElement[] {
  return grids.map((grid) => linkCard(pageIcon("pads"), grid.name, `${String(grid.columns)} × ${String(grid.rows)}`, padsHref(grid.id)));
}

/** Reads the grids again after each change of them. */
export function watchPads(first: Grid[] | { failure: unknown }, signal: AbortSignal, show: (pads: Pads) => void): void {
  const fail = (failure: unknown): void => {
    show(explain(failure));
  };
  const load = reloader(loadGrids, signal, (grids) => { show(cards(grids)); }, fail);
  const stop = listen((event) => {
    if (event.kind === "changed" && ["pads", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  if ("failure" in first) fail(first.failure);
  else show(cards(first));
}
