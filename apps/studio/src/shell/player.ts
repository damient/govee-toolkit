import "./player.css";
import { PAUSE, icon, PLAY } from "../components/icon/icon.ts";
import { type Library, type Player, library, pause, play, readState, running, seek, stop, timeOf } from "../core/library.ts";
import { fill, range } from "../components/range/range.ts";
import { clock } from "../core/time.ts";
import { element, typing } from "../core/dom.ts";
import { faultToast } from "../components/toast/toast.ts";
import { listen } from "../core/events.ts";
import { t } from "../core/i18n.ts";
import { type BasicScene, activeScene, basicScenes, loadBasicScenes, onActiveScene, onBasicScenes } from "../core/basic-scenes.ts";

export const STOP = "M5 5h14v14H5z";
/** How often the time moves while the player plays. */
const TICK_MS = 250;

function button(path: string): HTMLButtonElement {
  const node = element("button", "icon-button");
  node.type = "button";
  node.append(icon(path));
  return node;
}

function label(node: HTMLElement, text: string): void {
  node.setAttribute("aria-label", text);
  node.title = text;
}

/** The player holds a track, a scene, or both. */
function loaded(state: Player | null): state is Player {
  return state !== null && state.state !== "empty" && (state.track !== null || state.scene !== null);
}

/** The active scene of Home when the player holds its track alone. */
function homeScene(state: Player): BasicScene | undefined {
  if (state.track === null || state.scene !== null) return undefined;
  const id = activeScene();
  return basicScenes().find((scene) => scene.id === id && scene.track === state.track);
}

class Bar {
  readonly root = element("section", "player");
  private readonly name = element("span", "player-name");
  private readonly meta = element("span", "player-meta");
  private readonly seeker = range("player-seek", "");
  private readonly time = element("span", "player-time");
  private readonly toggle = button(PLAY);
  private readonly halt = button(STOP);
  private state: Player | null = null;
  private names: Library | null = null;
  /** The track and the scene of the last read of the names. */
  private asked: string | null = null;
  private timer = 0;
  /** True from the first move of the knob to its release: the tick leaves the knob to the user. */
  private dragging = false;

  constructor() {
    const text = element("div", "player-text");
    text.append(this.name, this.meta);
    this.seeker.step = "any";
    this.root.hidden = true;
    this.root.append(text, this.seeker, this.time, this.toggle, this.halt);
    this.seeker.addEventListener("input", () => {
      this.dragging = true;
      fill(this.seeker);
      this.showTime(Number(this.seeker.value), this.duration());
    });
    // The player seeks once, on release: a seek per move would flood the server.
    this.seeker.addEventListener("change", () => {
      const at = Number(this.seeker.value);
      seek(at).then(
        (state) => {
          this.dragging = false;
          this.show(state);
        },
        (failure: unknown) => {
          this.dragging = false;
          this.tick();
          faultToast(failure, t("player.label"));
        },
      );
    });
    this.toggle.addEventListener("click", () => {
      this.run(this.state?.state === "playing" ? pause : play);
    });
    this.halt.addEventListener("click", () => {
      this.run(stop);
    });
    onBasicScenes(() => {
      this.paint();
    });
    onActiveScene(() => {
      this.paint();
    });
  }

  show(state: Player): void {
    this.state = state;
    latest = state;
    states.dispatchEvent(new Event("state"));
    this.paint();
    // The names come with the first track or scene: a page with neither reads no library.
    // A track or a scene that the names do not hold is new: read them again, once for it.
    if (!loaded(state)) return;
    const key = `${state.track ?? ""}/${state.scene ?? ""}`;
    if (this.names === null || (this.asked !== key && !this.knows(state))) {
      this.asked = key;
      this.readNames();
    }
  }

  read(): void {
    // A server without the player answers `outdated`: the bar stays hidden.
    readState().then(
      (state) => {
        this.show(state);
      },
      () => null,
    );
  }

  private knows(state: Player): boolean {
    const names = this.names;
    if (names === null) return false;
    const track = names.tracks.find((item) => item.id === state.track);
    if (state.track !== null && track === undefined) return false;
    if (state.scene === null) return true;
    const scenes = track?.scenes ?? names.stageScenes;
    return scenes.some((item) => item.id === state.scene);
  }

  readNames(): void {
    library().then(
      (names) => {
        this.names = names;
        this.paint();
      },
      () => null,
    );
  }

  get named(): boolean {
    return this.names !== null;
  }

  /** Play or pause. Answer false when the bar is hidden. */
  toggleState(): boolean {
    const state = this.state;
    if (!running(state)) return false;
    this.run(state.state === "playing" ? pause : play);
    return true;
  }

  private run(command: () => Promise<Player>): void {
    command().then(
      (state) => {
        this.show(state);
      },
      (failure: unknown) => {
        faultToast(failure, t("player.label"));
      },
    );
  }

  private duration(): number {
    return this.state?.duration ?? this.names?.tracks.find((item) => item.id === this.state?.track)?.duration ?? 0;
  }

  private tick(): void {
    if (this.state === null) return;
    const total = this.duration();
    const now = Math.min(timeOf(this.state), total > 0 ? total : Infinity);
    this.seeker.disabled = total <= 0;
    if (this.dragging) return;
    this.seeker.max = String(total);
    this.seeker.value = String(now);
    fill(this.seeker);
    this.showTime(now, total);
  }

  private showTime(now: number, total: number): void {
    this.time.textContent = total > 0 ? `${clock(now)} / ${clock(total)}` : clock(now);
  }

  private paint(): void {
    const state = this.state;
    clearInterval(this.timer);
    // A stop ends the scene: the bar shows while the player plays or pauses.
    this.root.hidden = !running(state) || !loaded(state);
    if (!running(state) || !loaded(state)) return;
    // The menu bar panel shows the bar only while music plays or waits.
    this.root.toggleAttribute("data-music", state.track !== null || state.under !== null);
    this.root.setAttribute("aria-label", t("player.label"));
    const owner = this.names?.tracks.find((item) => item.id === state.track);
    const title = owner?.title ?? state.track ?? "";
    // A track that plays alone shows its title. A scene with no track shows its name.
    if (state.track === null && state.scene !== null) {
      this.name.textContent = this.names?.stageScenes.find((item) => item.id === state.scene)?.name ?? state.scene;
      this.meta.textContent = t("stage.nomusic");
    } else if (state.scene === null) {
      // A scene of Home plays its track alone: the bar names the scene, as for a scene of Stage.
      const scene = homeScene(state);
      this.name.textContent = scene?.name ?? title;
      this.meta.textContent = scene === undefined ? t("player.alone") : title;
    } else {
      this.name.textContent = owner?.scenes.find((item) => item.id === state.scene)?.name ?? state.scene;
      this.meta.textContent = title;
    }
    const playing = state.state === "playing";
    this.toggle.replaceChildren(icon(playing ? PAUSE : PLAY));
    label(this.toggle, t(playing ? "player.pause" : "player.play"));
    label(this.halt, t("player.stop"));
    this.seeker.setAttribute("aria-label", t("player.seek"));
    this.tick();
    if (playing) {
      this.timer = window.setInterval(() => {
        this.tick();
      }, TICK_MS);
    }
  }
}

let bar: Bar | null = null;
/** The last state that the bar showed, `null` before the first read. */
let latest: Player | null = null;
const states = new EventTarget();

export function playerState(): Player | null {
  return latest;
}

/** `listener` runs after each state that the bar shows. Answer the function that stops it. */
export function onPlayerState(listener: () => void): () => void {
  states.addEventListener("state", listener);
  return () => {
    states.removeEventListener("state", listener);
  };
}

/** Give the bar a state that a command of this page answered: the server sends no event to the page that sent it. */
export function notifyPlayer(state: Player): void {
  bar?.show(state);
}

/** Read the state again after a command of a page whose answer has another shape: the server sends no event to the page that sent it. */
export function refreshPlayer(): void {
  bar?.read();
}

/** The bar at the foot of the shell. It shows while the player holds a track. Space plays or pauses it. */
export function playerBar(app: HTMLElement): void {
  const mine = new Bar();
  bar = mine;
  app.append(mine.root);
  listen((event) => {
    // A `player` event carries the whole state: no read follows it.
    if (event.kind === "player") mine.show(event.state);
    if (event.kind !== "changed") return;
    if (event.what === "basic-scenes" || event.what === "all") loadBasicScenes().catch(() => null);
    if (event.what === "all") mine.read();
    if ((event.what === "library" || event.what === "all") && mine.named) mine.readNames();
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
  loadBasicScenes().catch(() => null);
}
