// Live, at `/live`: grids of pads that play the scenes and the tracks of the Library.

import "../library/library.css";
import "./live.css";
import { type Catalog, itemOf, loadCatalog, refreshCatalog } from "./items.ts";
import { START, askSize, confirmDelete, confirmShrink, lostPads } from "./grid-form.ts";
import { type Grid, type Pad, addGrid, deleteGrid, loadGrids, movePad, resized, saveGrid, withPad } from "../../core/live.ts";
import { type Hooks, SCREENS, padGrid, paintPads } from "./pads.ts";
import { cellOf, readLayout } from "./keys.ts";
import { element, typing } from "../../core/dom.ts";
import { explain, t } from "../../core/i18n.ts";
import { readText, writeLocal } from "../../core/prefs.ts";
import { alert } from "../../components/alert/alert.ts";
import { confirmLeave } from "../stage/save.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { guard } from "../../core/router.ts";
import { head } from "./toolbar.ts";
import { intro } from "./intro.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";
import { basicScenes, onActiveScene, onBasicScenes } from "../../core/basic-scenes.ts";
import { onPlayerState } from "../../shell/player.ts";
import { itemPanel } from "./panel.ts";
import { pressPad } from "./play.ts";
import { title } from "../../components/title/title.ts";

class LiveView {
  private grids: Grid[] | null = null;
  private catalog: Catalog | null = null;
  /** The grid on the screen. It stays in this browser. */
  private shown = readText("live.grid");
  /** The grid in Edit mode. Save writes it, Cancel drops it. `null` in Live mode. */
  private draft: Grid | null = null;
  /** The grid as Edit mode found it, to tell a change. */
  private base = "";
  /** The name that Save keeps when the user empties the field. */
  private baseName = "";
  /** The cell that a click on an item of the panel fills, in Edit mode. */
  private selected: number | null = null;
  private readonly body = element("div", "live-body");
  /** A newer read replaces an older one that answers late. */
  private turn = 0;
  private readonly hooks: Hooks = {
    press: (pad, name) => {
      if (this.catalog !== null) void pressPad(pad, this.catalog, name);
    },
    select: (at) => {
      this.selected = this.selected === at ? null : at;
      this.draw();
    },
    move: (from, to) => {
      if (this.draft === null) return;
      if (this.selected === from) this.selected = to;
      this.change(movePad(this.draft, from, to));
    },
    place: (at, target) => { this.place(target, at); },
    clear: (at) => { this.clear(at); },
  };

  private readonly view: HTMLElement;
  private readonly signal: AbortSignal;

  constructor(view: HTMLElement, signal: AbortSignal) {
    this.view = view;
    this.signal = signal;
    view.append(title({ text: t("nav.live") }), this.body);
    this.body.append(loading({ block: true }));
  }

  current(): Grid | null {
    return this.draft ?? this.grids?.find((grid) => grid.id === this.shown) ?? this.grids?.[0] ?? null;
  }

  dirty(): boolean {
    return this.draft !== null && JSON.stringify(this.draft) !== this.base;
  }

  private show(grids: Grid[], id?: string): void {
    this.grids = grids;
    if (id !== undefined) {
      this.shown = id;
      writeLocal("live.grid", id);
    }
    this.draw();
  }

  private change(next: Grid): void {
    this.draft = next;
    this.draw();
  }

  private edit(): void {
    const grid = this.current();
    if (grid === null) return;
    this.draft = { ...grid, pads: [...grid.pads] };
    this.base = JSON.stringify(this.draft);
    this.baseName = grid.name;
    this.draw();
  }

  private leave(grids?: Grid[]): void {
    this.draft = null;
    this.selected = null;
    if (grids === undefined) this.draw();
    else this.show(grids);
  }

  private save(): void {
    const draft = this.draft;
    if (draft === null) return;
    const name = draft.name.trim() === "" ? this.baseName : draft.name.trim();
    saveGrid({ ...draft, name }).then(
      (grids) => { this.leave(grids); },
      (failure: unknown) => { faultToast(failure, name); },
    );
  }

  /** Add a grid with a default name and size, and open it in Edit mode. */
  private async create(): Promise<void> {
    const name = t("live.grid.default", { n: String((this.grids?.length ?? 0) + 1) });
    try {
      const grids = await addGrid({ name, ...START, pads: [] });
      this.show(grids, grids.at(-1)?.id);
      this.edit();
    } catch (failure) {
      faultToast(failure, name);
    }
  }

  private async resize(): Promise<void> {
    const grid = this.draft;
    if (grid === null) return;
    const size = await askSize(grid);
    if (size === null) return;
    const lost = lostPads(grid, size.columns, size.rows);
    if (lost > 0 && !(await confirmShrink(lost))) return;
    this.change(resized(grid, size.columns, size.rows));
  }

  private async remove(): Promise<void> {
    const grid = this.draft;
    if (grid === null || !(await confirmDelete(grid))) return;
    deleteGrid(grid.id).then(
      (grids) => { this.leave(grids); },
      (failure: unknown) => { faultToast(failure, grid.name); },
    );
  }

  /** The first empty cell of the draft after `from`, in order and round. `null` when every cell has a pad. */
  private nextEmpty(from: number): number | null {
    const grid = this.draft;
    if (grid === null) return null;
    const cells = grid.columns * grid.rows;
    for (let step = 1; step <= cells; step += 1) {
      const at = (from + step) % cells;
      if (!grid.pads.some((pad) => pad.at === at)) return at;
    }
    return null;
  }

  /** Put `target` in the cell `at`, or in the selected cell, or in the first empty cell. The selection moves to the next empty cell. */
  private place(target: Omit<Pad, "at">, at?: number): void {
    if (this.draft === null) return;
    const cell = at ?? this.selected ?? this.nextEmpty(-1);
    if (cell === null) return;
    const next = withPad(this.draft, cell, target);
    this.draft = next;
    this.selected = at === undefined ? this.nextEmpty(cell) : this.selected;
    this.change(next);
  }

  private clear(at: number): void {
    if (this.draft !== null) this.change(withPad(this.draft, at, null));
  }

  /** The grid and, in Edit mode, the panel on its right. The panel keeps its scroll. */
  private content(grid: Grid, catalog: Catalog): HTMLElement[] {
    if (this.draft === null) return [padGrid(grid, catalog, "live", this.hooks)];
    const scroll = this.body.querySelector(".live-panel-body")?.scrollTop ?? 0;
    const panel = itemPanel(catalog, grid, this.selected, { place: (target) => { this.place(target); }, clear: (at) => { this.clear(at); } });
    requestAnimationFrame(() => {
      panel.querySelector(".live-panel-body")?.scrollTo({ top: scroll });
    });
    return [padGrid(grid, catalog, "edit", this.hooks, this.selected), panel];
  }

  draw(): void {
    if (this.signal.aborted || this.grids === null || this.catalog === null) return;
    const grid = this.current();
    const row = head({
      grids: this.grids,
      current: grid,
      editing: this.draft !== null,
      select: (id) => { this.show(this.grids ?? [], id); },
      edit: () => { this.edit(); },
      create: () => void this.create(),
      rename: (name) => { if (this.draft !== null) this.draft.name = name; },
      resize: () => void this.resize(),
      remove: () => void this.remove(),
      cancel: () => { this.leave(); },
      save: () => { this.save(); },
    });
    this.view.replaceChildren(row, this.body);
    this.body.classList.toggle("editing", this.draft !== null && grid !== null);
    this.body.replaceChildren(...(grid === null ? [intro(() => void this.create())] : this.content(grid, this.catalog)));
  }

  /** Mark the pad that the player holds. */
  paint(): void {
    const grid = this.current();
    const root = this.body.querySelector<HTMLElement>(".live-pads");
    if (grid !== null && root !== null) paintPads(root, grid);
  }

  readGrids(): void {
    const mine = ++this.turn;
    const catalog = this.catalog === null ? loadCatalog() : Promise.resolve(this.catalog);
    Promise.all([loadGrids(), catalog]).then(
      ([grids, read]) => {
        if (mine !== this.turn || this.signal.aborted) return;
        this.catalog = read;
        this.show(grids);
      },
      (failure: unknown) => {
        if (mine !== this.turn || this.signal.aborted || this.grids !== null) return;
        this.body.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
      },
    );
  }

  /** Read again the part of the catalog that the change `what` touched. */
  readCatalog(what: string): void {
    if (this.catalog === null) return;
    refreshCatalog(this.catalog, what).then(
      (catalog) => {
        this.take(catalog);
      },
      () => null,
    );
  }

  /** The player bar reads the basic scenes again: the catalog takes its list. */
  takeBasic(): void {
    if (this.catalog !== null) this.take({ ...this.catalog, basic: basicScenes() });
  }

  private take(catalog: Catalog): void {
    this.catalog = catalog;
    // A redraw in Edit mode would take the focus from the name field.
    if (this.draft === null) this.draw();
  }

  /** Live mode: the key of a pad plays it. */
  key(event: KeyboardEvent): void {
    if (this.draft !== null || event.repeat || event.metaKey || event.ctrlKey || event.altKey || typing(event)) return;
    const grid = this.current();
    if (grid === null || this.catalog === null || document.querySelector("dialog[open]") !== null) return;
    const at = cellOf(event.code, grid.columns, grid.rows);
    const pad: Pad | undefined = at === null ? undefined : grid.pads.find((item) => item.at === at);
    const item = pad === undefined ? null : itemOf(this.catalog, pad);
    if (pad === undefined || item === null) return;
    event.preventDefault();
    const node = this.body.querySelector<HTMLElement>(`[data-at="${String(pad.at)}"]`);
    node?.animate([{ transform: "scale(.96)" }, { transform: "none" }], { duration: 160 });
    void pressPad(pad, this.catalog, item.name);
  }
}

export function livePage(view: HTMLElement, signal: AbortSignal): void {
  const page = new LiveView(view, signal);
  document.addEventListener("keydown", (event) => { page.key(event); }, { signal });
  guard(() => (page.dirty() ? confirmLeave(t("live.leave.body")) : Promise.resolve(true)), signal);
  const paint = (): void => { page.paint(); };
  const stops = [
    onPlayerState(paint),
    onActiveScene(paint),
    listen((event) => {
      if (event.kind !== "changed") return;
      if (event.what === "live" || event.what === "all") page.readGrids();
      if (["library", "rooms", "devices", "all"].includes(event.what)) page.readCatalog(event.what);
    }),
    onBasicScenes(() => {
      page.takeBasic();
    }),
  ];
  signal.addEventListener("abort", () => {
    for (const stop of stops) stop();
  });
  for (const screen of SCREENS) screen.addEventListener("change", () => { page.draw(); }, { signal });
  readLayout(() => { page.draw(); });
  page.readGrids();
}
