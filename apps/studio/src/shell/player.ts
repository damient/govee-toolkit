import "./player.css";
import { type Library, type Player, readPlayers, running, sharedLibrary } from "../core/library.ts";
import { Row, knows, loaded } from "./player-row.ts";
import { element, typing } from "../core/dom.ts";
import { listen } from "../core/events.ts";
import { loadBasicScenes } from "../core/basic-scenes.ts";
import { loadStageFavorites } from "../core/stage-favorites.ts";
import { rooms } from "../core/api.ts";

/** One line per player, by audio output (`""` for the default). A room that has its own output plays at the same time as the others. */
class Bar {
  readonly root = element("div", "players");
  private readonly rows = new Map<string, Row>();
  /** The keys of the players, the last change at the end. */
  private order: string[] = [];
  private names = new Map<string, string>();
  /** The names of the tracks and the scenes, for every line. */
  private library: Library | null = null;
  /** The track and the scene of the last read: a name that the library does not hold reads it once. */
  private asked: string | null = null;

  constructor() {
    // Each line is a region named Player: the box around them carries no name.
    this.root.hidden = true;
  }

  show(state: Player): void {
    const key = state.device ?? "";
    let row = this.rows.get(key);
    if (row === undefined) {
      row = new Row();
      this.rows.set(key, row);
      // The default output comes first.
      if (key === "") this.root.prepend(row.root);
      else this.root.append(row.root);
    }
    if (this.library !== null) row.useNames(this.library);
    row.show(state);
    this.order = [...this.order.filter((item) => item !== key), key];
    this.paint();
    if (!loaded(state)) return;
    const named = `${state.track ?? ""}/${state.scene ?? ""}`;
    if (this.library === null || (this.asked !== named && !knows(this.library, state))) {
      this.asked = named;
      this.readNames();
    }
  }

  /** The state that the bar shows first: the player that changed last and plays or pauses, else the default player. */
  latest(): Player | null {
    const key = this.last((item) => running(this.rows.get(item)?.state ?? null));
    return this.rows.get(key ?? "")?.state ?? null;
  }

  /** Play or pause the player that changed last. Answer false when no line shows. */
  toggleState(): boolean {
    const key = this.last((item) => this.rows.get(item)?.shown === true);
    return key !== undefined && (this.rows.get(key)?.toggleState() ?? false);
  }

  /** The player that changed last among those that pass `test`. */
  private last(test: (key: string) => boolean): string | undefined {
    for (let at = this.order.length - 1; at >= 0; at -= 1) {
      const key = this.order[at];
      if (key !== undefined && test(key)) return key;
    }
    return undefined;
  }

  read(): void {
    // A server without the player answers `outdated`: the bar stays hidden.
    readPlayers().then(
      (all) => {
        for (const state of all) this.show(state);
      },
      () => null,
    );
  }

  readRooms(): void {
    rooms().then(
      (list) => {
        this.names = new Map(list.map((room) => [room.id, room.name]));
        this.paint();
      },
      () => null,
    );
  }

  readNames(): void {
    sharedLibrary().then(
      (names) => {
        this.library = names;
        for (const row of this.rows.values()) row.useNames(names);
      },
      () => null,
    );
  }

  /** Read the names again only once a line needed them. */
  renameAll(): void {
    if (this.library !== null) this.readNames();
  }

  private paint(): void {
    const shown = [...this.rows.values()].filter((row) => row.shown);
    this.root.hidden = shown.length === 0;
    // One line needs no room: the room shows when two players play at the same time.
    for (const row of this.rows.values()) {
      const room = row.state?.room ?? null;
      row.room(shown.length > 1 && room !== null ? (this.names.get(room) ?? room) : null);
    }
    states.dispatchEvent(new Event("state"));
  }
}

let bar: Bar | null = null;
const states = new EventTarget();

/** The state that the bar shows first: the player that changed last and plays or pauses, else the default player. */
export function playerState(): Player | null {
  return bar?.latest() ?? null;
}

/** `listener` runs after each state that the bar shows. Answer the function that stops it. */
export function onPlayerState(listener: () => void): () => void {
  states.addEventListener("state", listener);
  return () => {
    states.removeEventListener("state", listener);
  };
}

/** The bar at the foot of the shell. It shows while a player holds a track or a scene. Space plays or pauses the player that changed last. */
export function playerBar(app: HTMLElement): void {
  const mine = new Bar();
  bar = mine;
  app.append(mine.root);
  listen((event) => {
    // A `player` event carries the whole state: no read follows it.
    if (event.kind === "player") mine.show(event.state);
    if (event.kind !== "changed") return;
    if (event.what === "basic-scenes" || event.what === "all") loadBasicScenes().catch(() => null);
    if (event.what === "library" || event.what === "all") loadStageFavorites().catch(() => null);
    if (event.what === "all") mine.read();
    if (event.what === "rooms" || event.what === "all") mine.readRooms();
    if (event.what === "library" || event.what === "all") mine.renameAll();
  });
  // On `window`: a page that gives Space its own meaning listens on `document` and prevents the default.
  // Out of a text field, Space presses no button, scrolls nothing and leaves no focus ring.
  addEventListener("keydown", (event) => {
    if (event.key !== " " || event.metaKey || event.ctrlKey || event.altKey || typing(event)) return;
    const handled = event.defaultPrevented;
    event.preventDefault();
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    if (handled || event.repeat) return;
    mine.toggleState();
  });
  // A button takes Space on its release.
  addEventListener("keyup", (event) => {
    if (event.key === " " && !typing(event)) event.preventDefault();
  });
  mine.read();
  mine.readRooms();
  loadBasicScenes().catch(() => null);
}
