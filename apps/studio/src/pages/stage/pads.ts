import { type Grid, loadGrids } from "../../core/pads.ts";
import { explain } from "../../core/i18n.ts";
import { linkCard } from "../../components/cards/cards.ts";
import { listen } from "../../core/events.ts";
import { padsHref } from "../../core/pads-paths.ts";
import { pageIcon } from "../../components/icon/pages.ts";
import { reloader } from "../../core/reload.ts";

/** The grids, or the text of the failure. */
export type Pads = Grid[] | string;

export function padCards(grids: Grid[]): HTMLLIElement[] {
  return grids.map((grid) => linkCard(pageIcon("pads"), grid.name, `${String(grid.columns)} × ${String(grid.rows)}`, padsHref(grid.id)));
}

export function watchPads(first: Grid[] | { failure: unknown }, signal: AbortSignal, show: (pads: Pads) => void): void {
  const fail = (failure: unknown): void => {
    show(explain(failure));
  };
  const load = reloader(loadGrids, signal, (grids) => { show(grids); }, fail);
  const stop = listen((event) => {
    if (event.kind === "changed" && ["pads", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  if ("failure" in first) fail(first.failure);
  else show(first);
}
