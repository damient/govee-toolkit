import { type PlayerState, load, output, player, seek, transport } from "../../../core/stage.ts";
import type { Editor } from "./edit.ts";
import { element } from "../../../core/dom.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { icon } from "../../../components/icon/icon.ts";
import { t } from "../../../core/i18n.ts";
import { refreshPlayer } from "../../../shell/player.ts";

const PLAY = "M7 4v16l13-8z";
const PAUSE = "M7 4h3v16H7zM14 4h3v16h-3z";

export const clockText = (seconds: number): string => {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};

/** The position of the player, between two messages of the server. */
export class Clock {
  state = "stopped";
  track: string | null = null;
  scene: string | null = null;
  private base = 0;
  private at = performance.now();

  now(): number {
    return this.state === "playing" ? this.base + (performance.now() - this.at) / 1000 : this.base;
  }

  set(state: PlayerState): void {
    Object.assign(this, { state: state.state, track: state.track, scene: state.scene });
    this.move(state.t);
  }

  move(seconds: number): void {
    this.base = seconds;
    this.at = performance.now();
  }

  /** The player holds the scene of `editor`. */
  holds(editor: Editor): boolean {
    return this.track === editor.track.id && this.scene === editor.id;
  }
}

/** Take the state that a command answered, or what the command implies when the answer has another shape. */
function answer(clock: Clock, state: PlayerState | null, implied: Partial<PlayerState>): void {
  refreshPlayer();
  if (state) {
    clock.set(state);
    return;
  }
  Object.assign(clock, { state: implied.state ?? clock.state, track: implied.track ?? clock.track, scene: implied.scene ?? clock.scene });
  clock.move(implied.t ?? clock.now());
}

async function loadIn(clock: Clock, editor: Editor): Promise<void> {
  answer(clock, await load(editor.track.id, editor.id), { state: "stopped", track: editor.track.id, scene: editor.id, t: 0 });
}

/** Load the scene of `editor` in the player, unless it plays another one. */
export async function prepare(clock: Clock, editor: Editor): Promise<void> {
  clock.set(await player());
  if (clock.holds(editor) || clock.state === "playing") return;
  await loadIn(clock, editor);
}

export async function toggle(clock: Clock, editor: Editor): Promise<void> {
  try {
    if (clock.state === "playing" && clock.holds(editor)) {
      answer(clock, await transport("pause"), { state: "paused" });
      return;
    }
    if (!clock.holds(editor)) await loadIn(clock, editor);
    answer(clock, await transport("play"), { state: "playing" });
  } catch (error) {
    faultToast(error, t("stage.play.failed"));
  }
}

export async function seekTo(clock: Clock, editor: Editor, at: number): Promise<void> {
  const target = Math.max(0, Math.min(editor.duration, at));
  try {
    if (!clock.holds(editor)) await loadIn(clock, editor);
    answer(clock, await seek(target), { t: target });
  } catch (error) {
    faultToast(error, t("stage.play.failed"));
  }
}

/** Play or pause, the time, and the switch that sends the frames to the lights. */
export function transportBar(clock: Clock, editor: Editor): { root: HTMLElement; tick: () => void } {
  const root = element("div", "stage-transport");
  const play = element("button", "icon-button stage-play");
  play.type = "button";
  play.addEventListener("click", () => void toggle(clock, editor));
  const time = element("span", "stage-time");
  const lights = element("button", "switch");
  lights.type = "button";
  lights.setAttribute("role", "switch");
  lights.setAttribute("aria-checked", "true");
  lights.setAttribute("aria-label", t("stage.output.lights"));
  lights.addEventListener("click", () => {
    const on = lights.getAttribute("aria-checked") !== "true";
    lights.setAttribute("aria-checked", String(on));
    output(on, true).catch((error: unknown) => {
      lights.setAttribute("aria-checked", String(!on));
      faultToast(error, t("stage.output.failed"));
    });
  });
  const label = element("span", "stage-switch-label", t("stage.output.lights"));
  root.append(play, time, element("span", "stage-grow"), label, lights);
  let shown = "";
  const tick = (): void => {
    const playing = clock.state === "playing" && clock.holds(editor);
    const key = playing ? "pause" : "play";
    if (shown !== key) {
      shown = key;
      play.replaceChildren(icon(playing ? PAUSE : PLAY));
      play.setAttribute("aria-label", t(playing ? "stage.pause" : "stage.play"));
    }
    const at = clock.holds(editor) ? clock.now() : 0;
    time.textContent = `${clockText(at)} / ${clockText(editor.duration)}`;
  };
  tick();
  return { root, tick };
}
