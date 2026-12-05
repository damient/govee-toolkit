import { type PlayerState, load, player, seek, transport } from "../../../core/stage.ts";
import type { Editor } from "./edit.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { t } from "../../../core/i18n.ts";
import { follow } from "../output.ts";
import { refreshPlayer } from "../../../shell/player.ts";
import { clearActiveScene } from "../../../core/basic-scenes.ts";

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
    follow(state);
    this.move(state.t);
  }

  move(seconds: number): void {
    this.base = seconds;
    this.at = performance.now();
  }

  /** The player holds the scene of `editor`. */
  holds(editor: Editor): boolean {
    return this.track === editor.trackId && this.scene === editor.id;
  }
}

/** Take the state that a command answered, or what the command implies when the answer has another shape. */
function answer(clock: Clock, state: PlayerState | null, implied: Partial<PlayerState>): void {
  refreshPlayer();
  if (state) {
    clock.set(state);
    return;
  }
  Object.assign(clock, {
    state: implied.state ?? clock.state,
    track: implied.track === undefined ? clock.track : implied.track,
    scene: implied.scene ?? clock.scene,
  });
  clock.move(implied.t ?? clock.now());
}

/** A load reads the file: the changes that are not saved go to the player again after it. */
async function loadIn(clock: Clock, editor: Editor): Promise<void> {
  answer(clock, await load(editor.trackId, editor.id), { state: "stopped", track: editor.trackId, scene: editor.id, t: 0 });
  await editor.resend();
}

/** Load the scene again: the player takes a new duration at a load, from the file. */
export async function reload(clock: Clock, editor: Editor): Promise<void> {
  try {
    if (clock.holds(editor)) await loadIn(clock, editor);
  } catch (error) {
    faultToast(error, t("stage.play.failed"));
  }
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
    // The Stage scene paints the lights from now: the basic scene is not active.
    clearActiveScene();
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

/** Stop the Stage scene that the player holds when `signal` aborts: the page goes. A close of the tab stops it too. */
export function stopOnLeave(clock: Clock, signal: AbortSignal): void {
  const holds = (): boolean => clock.scene !== null && clock.state !== "stopped";
  addEventListener("pagehide", () => {
    if (holds()) navigator.sendBeacon("/api/player/stop");
  }, { signal });
  signal.addEventListener("abort", () => {
    if (!holds()) return;
    transport("stop")
      .then(refreshPlayer)
      .catch((error: unknown) => {
        faultToast(error, t("stage.play.failed"));
      });
  });
}
