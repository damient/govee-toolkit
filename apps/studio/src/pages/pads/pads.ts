import "../library/library.css";
import "./pads.css";
import { type Catalog, loadCatalog, refreshCatalog } from "./items.ts";
import { START, askSize, confirmDelete, confirmShrink, lostPads } from "./grid-form.ts";
import { type Grid, type Pad, addGrid, deleteGrid, loadGrids, movePad, resized, saveGrid, withPad } from "../../core/pads.ts";
import { type Hooks, padGrid, paintPads } from "./cells.ts";
import { readLayout } from "./keys.ts";
import { element, typing } from "../../core/dom.ts";
import { explain, t } from "../../core/i18n.ts";
import { alert } from "../../components/alert/alert.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { go } from "../../core/router.ts";
import { type SaveButton, Saved, saveButton } from "../../components/save/save.ts";
import { NEW_GRID, gridOfPath, padsHref } from "./paths.ts";
import { head } from "./toolbar.ts";
import { listen } from "../../core/events.ts";
import { loading } from "../../components/loading/loading.ts";
import { basicScenes, onActiveScene, onBasicScenes } from "../../core/basic-scenes.ts";
import { onPlayerState } from "../../shell/player.ts";
import { itemPanel } from "./panel.ts";
import { pressKey, pressPad } from "./play.ts";
import { title } from "../../components/title/title.ts";

const BACK = "/stage";

class PadsView {
  private grids: Grid[] | null = null;
  private catalog: Catalog | null = null;
  private readonly id: string;
  /** `null` in Play mode. */
  private draft: Grid | null = null;
  private readonly last = new Saved(() => this.draft);
  private readonly saver: SaveButton;
  /** The name that Save keeps when the user empties the field. */
  private baseName = "";
  private selected: number | null = null;
  private readonly body = element("div", "pads-body");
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

  constructor(view: HTMLElement, signal: AbortSignal, id: string) {
    this.view = view;
    this.signal = signal;
    this.id = id;
    this.saver = saveButton({
      dirty: () => this.dirty(),
      // A new grid can be saved before a change.
      ready: () => this.draft !== null && (this.draft.id === "" || this.last.dirty()),
      write: () => this.save(),
      label: t("pads.grid.save"),
      failed: () => this.name(),
      leave: t("pads.leave.body"),
    }, signal);
    // The title of a grid gets its name with the grids. Until then, the back link holds its place.
    view.append(title({ text: "", back: BACK }), this.body);
    this.body.append(loading({ block: true }));
  }

  current(): Grid | null {
    if (this.id === NEW_GRID) return this.draft;
    return this.draft ?? this.grids?.find((grid) => grid.id === this.id) ?? null;
  }

  dirty(): boolean {
    return this.draft !== null && this.last.dirty();
  }

  private show(grids: Grid[]): void {
    this.grids = grids;
    if (this.id === NEW_GRID && this.draft === null) {
      this.draft = { id: "", name: t("pads.grid.default", { n: String(grids.length + 1) }), ...START, pads: [] };
      this.baseName = this.draft.name;
      this.last.take();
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
    this.last.take();
    this.baseName = grid.name;
    this.draw();
  }

  private leave(grids: Grid[]): void {
    this.draft = null;
    this.selected = null;
    this.show(grids);
  }

  /** The name that Save keeps: the field, or the name before the edit when the field is empty. */
  private name(): string {
    const typed = this.draft?.name.trim() ?? "";
    return typed === "" ? this.baseName : typed;
  }

  private async save(): Promise<void> {
    const draft = this.draft;
    if (draft === null) return;
    const name = this.name();
    if (draft.id !== "") {
      this.leave(await saveGrid({ ...draft, name }));
      return;
    }
    const { id: _, ...rest } = draft;
    const made = (await addGrid({ ...rest, name })).at(-1);
    this.draft = null;
    go(made ? padsHref(made.id) : BACK, true);
  }

  private setRoom(room: string | null): void {
    if (this.draft === null) return;
    if (room === null) delete this.draft.room;
    else this.draft.room = room;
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
      () => {
        this.draft = null;
        go(BACK, true);
      },
      (failure: unknown) => { faultToast(failure, grid.name); },
    );
  }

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

  private content(grid: Grid, catalog: Catalog): HTMLElement[] {
    if (this.draft === null) return [padGrid(grid, catalog, "play", this.hooks)];
    const scroll = this.body.querySelector(".pads-panel-body")?.scrollTop ?? 0;
    const panel = itemPanel(catalog, grid, this.selected, { place: (target) => { this.place(target); }, clear: (at) => { this.clear(at); } });
    requestAnimationFrame(() => {
      panel.querySelector(".pads-panel-body")?.scrollTo({ top: scroll });
    });
    return [padGrid(grid, catalog, "edit", this.hooks, this.selected), panel];
  }

  draw(): void {
    if (this.signal.aborted || this.grids === null || this.catalog === null) return;
    const grid = this.current();
    if (grid === null) {
      go(BACK, true);
      return;
    }
    const row = head({
      current: grid,
      editing: this.draft !== null,
      fresh: this.draft?.id === "",
      edit: () => { this.edit(); },
      rename: (name) => { if (this.draft !== null) this.draft.name = name; },
      rooms: this.catalog.rooms,
      setRoom: (room) => { this.setRoom(room); },
      resize: () => void this.resize(),
      remove: () => void this.remove(),
      save: this.saver,
    });
    this.view.replaceChildren(row, this.body);
    this.body.classList.toggle("editing", this.draft !== null);
    this.body.replaceChildren(...this.content(grid, this.catalog));
  }

  paint(): void {
    const grid = this.current();
    const root = this.body.querySelector<HTMLElement>(".pads-board");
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

  readCatalog(what: string): void {
    if (this.catalog === null) return;
    refreshCatalog(this.catalog, what).then((catalog) => { this.take(catalog); }, () => null);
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

  key(event: KeyboardEvent): void {
    if (this.draft !== null || event.repeat || event.metaKey || event.ctrlKey || event.altKey || typing(event)) return;
    const grid = this.current();
    if (grid === null || this.catalog === null || document.querySelector("dialog[open]") !== null) return;
    if (pressKey(event, grid, this.catalog, this.body)) event.preventDefault();
  }
}

/** The Stage page lists the grids, so `/stage-pads` goes there. */
export function padsPage(view: HTMLElement, signal: AbortSignal): void {
  const id = gridOfPath();
  if (id === null) {
    go(BACK, true, true);
    return;
  }
  const page = new PadsView(view, signal, id);
  document.addEventListener("keydown", (event) => { page.key(event); }, { signal });
  const paint = (): void => { page.paint(); };
  const stops = [
    onPlayerState(paint),
    onActiveScene(paint),
    listen((event) => {
      if (event.kind !== "changed") return;
      if (event.what === "pads" || event.what === "all") page.readGrids();
      if (["library", "rooms", "devices", "all"].includes(event.what)) page.readCatalog(event.what);
    }),
    onBasicScenes(() => {
      page.takeBasic();
    }),
  ];
  signal.addEventListener("abort", () => {
    for (const stop of stops) stop();
  });
  readLayout(() => { page.draw(); });
  page.readGrids();
}
