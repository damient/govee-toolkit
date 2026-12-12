import { clamp } from "../../../core/math.ts";
import { type Player, editScene, pause, play, query, readState, seek, stop } from "../../../core/library.ts";
import type { Editor } from "./edit.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { t } from "../../../core/i18n.ts";
import { follow } from "../output.ts";
import { notifyPlayer } from "../../../shell/player.ts";
import { clearActiveScene } from "../../../core/basic-scenes.ts";

/** The position of the player, between two messages of the server. */
export class Clock {
  /** The player of this room: the player of its audio output. */
  readonly target: { room: string };
  state = "stopped";
  track: string | null = null;
  scene: string | null = null;
  private base = 0;
  private at = performance.now();

  constructor(room: string) {
    this.target = { room };
  }

  now(): number {
    return this.state === "playing" ? this.base + (performance.now() - this.at) / 1000 : this.base;
  }

  set(state: Player): void {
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

/** Take the state that a command answered. The server sends no event to the page that sent the command. */
function answer(clock: Clock, state: Player): void {
  notifyPlayer(state);
  clock.set(state);
}

/** A load reads the file: the changes that are not saved go to the player again after it. */
async function loadIn(clock: Clock, editor: Editor): Promise<void> {
  answer(clock, await editScene(editor.trackId, editor.id));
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
  clock.set(await readState(clock.target));
  if (clock.holds(editor) || clock.state === "playing") return;
  await loadIn(clock, editor);
}

export async function toggle(clock: Clock, editor: Editor): Promise<void> {
  try {
    if (clock.state === "playing" && clock.holds(editor)) {
      answer(clock, await pause(clock.target));
      return;
    }
    if (!clock.holds(editor)) await loadIn(clock, editor);
    // The Stage scene paints the lights from now: the basic scene is not active.
    clearActiveScene();
    answer(clock, await play(clock.target));
  } catch (error) {
    faultToast(error, t("stage.play.failed"));
  }
}

export async function seekTo(clock: Clock, editor: Editor, at: number): Promise<void> {
  const target = clamp(at, [0, editor.duration]);
  try {
    if (!clock.holds(editor)) await loadIn(clock, editor);
    answer(clock, await seek(target, clock.target));
  } catch (error) {
    faultToast(error, t("stage.play.failed"));
  }
}

/** Stop the Stage scene that the player holds when `signal` aborts: the page goes. A close of the tab stops it too. */
export function stopOnLeave(clock: Clock, signal: AbortSignal): void {
  const holds = (): boolean => clock.scene !== null && clock.state !== "stopped";
  addEventListener("pagehide", () => {
    if (holds()) navigator.sendBeacon(`/api/player/stop${query(clock.target)}`);
  }, { signal });
  signal.addEventListener("abort", () => {
    if (!holds()) return;
    stop(clock.target)
      .then(notifyPlayer)
      .catch((error: unknown) => {
        faultToast(error, t("stage.play.failed"));
      });
  });
}
