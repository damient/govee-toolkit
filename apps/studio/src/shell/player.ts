import "./player.css";
import { ALERT, icon } from "../components/icon/icon.ts";
import { type Library, type Player, library, pause, play, readState, stop, timeOf } from "../core/library.ts";
import { clock } from "../core/time.ts";
import { element } from "../core/dom.ts";
import { faultToast } from "../components/toast/toast.ts";
import { listen } from "../core/events.ts";
import { t } from "../core/i18n.ts";

const PLAY = "M7 4v16l13-8z";
const PAUSE = "M6 5h4v14H6zM14 5h4v14h-4z";
const STOP = "M5 5h14v14H5z";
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

class Bar {
  readonly root = element("section", "player");
  private readonly name = element("span", "player-name");
  private readonly meta = element("span", "player-meta");
  private readonly fill = element("i", "player-fill");
  private readonly time = element("span", "player-time");
  private readonly fault = element("span", "player-fault");
  private readonly toggle = button(PLAY);
  private readonly halt = button(STOP);
  private state: Player | null = null;
  private names: Library | null = null;
  private timer = 0;

  constructor() {
    const text = element("div", "player-text");
    text.append(this.name, this.meta);
    const track = element("div", "player-track");
    track.append(this.fill);
    this.fault.append(icon(ALERT));
    this.root.hidden = true;
    this.root.append(text, track, this.time, this.fault, this.toggle, this.halt);
    this.toggle.addEventListener("click", () => {
      this.run(this.state?.state === "playing" ? pause : play);
    });
    this.halt.addEventListener("click", () => {
      this.run(stop);
    });
  }

  show(state: Player): void {
    this.state = state;
    this.paint();
    // The names come with the first scene: a page with no scene reads no library.
    if (state.scene !== null && this.names === null) this.readNames();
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
    this.time.textContent = total > 0 ? `${clock(now)} / ${clock(total)}` : clock(now);
    this.fill.style.inlineSize = total > 0 ? `${(100 * now) / total}%` : "0";
  }

  private paint(): void {
    const state = this.state;
    clearInterval(this.timer);
    this.root.hidden = state === null || state.state === "empty" || state.scene === null;
    if (state === null || state.state === "empty" || state.scene === null) return;
    this.root.setAttribute("aria-label", t("player.label"));
    const owner = this.names?.tracks.find((item) => item.id === state.track);
    this.name.textContent = owner?.scenes.find((item) => item.id === state.scene)?.name ?? state.scene;
    this.meta.textContent = owner?.title ?? state.track ?? "";
    const playing = state.state === "playing";
    this.toggle.replaceChildren(icon(playing ? PAUSE : PLAY));
    label(this.toggle, t(playing ? "player.pause" : "player.play"));
    label(this.halt, t("player.stop"));
    this.halt.disabled = state.state === "stopped";
    this.fault.hidden = state.faults.length === 0;
    this.fault.title = t("player.faults");
    this.tick();
    if (playing) {
      this.timer = window.setInterval(() => {
        this.tick();
      }, TICK_MS);
    }
  }
}

let bar: Bar | null = null;

/** Give the bar a state that a command of this page answered: the server sends no event to the page that sent it. */
export function notifyPlayer(state: Player): void {
  bar?.show(state);
}

/** Read the state again after a command of a page whose answer has another shape: the server sends no event to the page that sent it. */
export function refreshPlayer(): void {
  bar?.read();
}

/** The bar at the foot of the shell. It shows while the player holds a scene. */
export function playerBar(app: HTMLElement): void {
  const mine = new Bar();
  bar = mine;
  app.append(mine.root);
  listen((event) => {
    // A `player` event carries the whole state: no read follows it.
    if (event.kind === "player") mine.show(event.state);
    if (event.kind !== "changed") return;
    if (event.what === "all") mine.read();
    if ((event.what === "library" || event.what === "all") && mine.named) mine.readNames();
  });
  mine.read();
}
