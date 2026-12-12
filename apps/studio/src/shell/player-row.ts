// One line of the player bar: the state of one player, with its controls.

import { PAUSE, PLAY, STOP, icon } from "../components/icon/icon.ts";
import { type Library, type Player, type Target, library, pause, play, running, seek, stop, targetOf, timeOf } from "../core/library.ts";
import { fill, range } from "../components/range/range.ts";
import { clock } from "../core/time.ts";
import { element } from "../core/dom.ts";
import { faultToast } from "../components/toast/toast.ts";
import { t } from "../core/i18n.ts";
import { onActiveScene, onBasicScenes } from "../core/basic-scenes.ts";
import { sceneOfTrack } from "../core/marks.ts";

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

export function loaded(state: Player | null): state is Player {
  return state !== null && state.state !== "empty" && (state.track !== null || state.scene !== null);
}

export class Row {
  readonly root = element("section", "player");
  private readonly name = element("span", "player-name");
  private readonly meta = element("span", "player-meta");
  private readonly seeker = range("player-seek", "");
  private readonly time = element("span", "player-time");
  private readonly toggle = button(PLAY);
  private readonly halt = button(STOP);
  state: Player | null = null;
  /** The name of the room, shown while the bar holds more than one line. */
  private place: string | null = null;
  private names: Library | null = null;
  private asked: string | null = null;
  private timer = 0;
  /** True from the first move of the knob to its release: the tick leaves the knob to the user. */
  private dragging = false;

  constructor() {
    const text = element("div", "player-text");
    text.append(this.name, this.meta);
    this.seeker.step = "any";
    this.root.hidden = true;
    this.root.setAttribute("aria-label", t("player.label"));
    label(this.halt, t("player.stop"));
    this.seeker.setAttribute("aria-label", t("player.seek"));
    this.root.append(text, this.seeker, this.time, this.toggle, this.halt);
    this.seeker.addEventListener("input", () => {
      this.dragging = true;
      fill(this.seeker);
      this.showTime(Number(this.seeker.value), this.duration());
    });
    // The player seeks once, on release: a seek per move would flood the server.
    this.seeker.addEventListener("change", () => {
      const at = Number(this.seeker.value);
      seek(at, this.target()).then(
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

  private target(): Target {
    return this.state === null ? undefined : targetOf(this.state);
  }

  /** True while the line shows: its player plays or pauses a track or a scene. */
  get shown(): boolean {
    return running(this.state) && loaded(this.state);
  }

  show(state: Player): void {
    this.state = state;
    this.paint();
    // A track or a scene that the names do not hold is new: read the names again, once for it.
    if (!loaded(state)) return;
    const named = `${state.track ?? ""}/${state.scene ?? ""}`;
    if (this.names === null || (this.asked !== named && !this.knows(state))) {
      this.asked = named;
      this.readNames();
    }
  }

  /** Name the room before the track, or show no room with `null`. */
  room(place: string | null): void {
    if (place === this.place) return;
    this.place = place;
    this.paint();
  }

  private knows(state: Player): boolean {
    const names = this.names;
    if (names === null) return false;
    const track = names.tracks.find((item) => item.id === state.track);
    if (state.track !== null && track === undefined) return false;
    if (state.scene === null) return true;
    const scenes = track?.scenes ?? names.scenes;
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

  private run(command: (target?: Target) => Promise<Player>): void {
    command(this.target()).then(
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
    // A stop ends the scene: the line shows while the player plays or pauses.
    this.root.hidden = !running(state) || !loaded(state);
    if (!running(state) || !loaded(state)) return;
    // The menu bar panel shows the bar only while music plays or waits.
    this.root.toggleAttribute("data-music", state.track !== null || state.under !== null);
    const owner = this.names?.tracks.find((item) => item.id === state.track);
    const title = owner?.title ?? state.track ?? "";
    if (state.track === null && state.scene !== null) {
      this.name.textContent = this.names?.scenes.find((item) => item.id === state.scene)?.name ?? state.scene;
      this.meta.textContent = t("stage.nomusic");
    } else if (state.scene === null) {
      // A scene of Home plays its track alone: the bar names the scene, as for a scene of Stage.
      const scene = state.track === null ? undefined : sceneOfTrack(state.track);
      this.name.textContent = scene?.name ?? title;
      this.meta.textContent = scene === undefined ? t("player.alone") : title;
    } else {
      this.name.textContent = owner?.scenes.find((item) => item.id === state.scene)?.name ?? state.scene;
      this.meta.textContent = title;
    }
    if (this.place !== null) this.meta.textContent = `${this.place} · ${this.meta.textContent}`;
    const playing = state.state === "playing";
    this.toggle.replaceChildren(icon(playing ? PAUSE : PLAY));
    label(this.toggle, t(playing ? "player.pause" : "player.play"));
    this.tick();
    if (playing) {
      this.timer = window.setInterval(() => {
        this.tick();
      }, TICK_MS);
    }
  }
}
