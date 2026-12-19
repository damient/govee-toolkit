import { type Cue, type Effect, type Layer, type Lens, type Library, type Music, type Row, type Scene, type Track, effectOf, liveScene, saveScene } from "../../../core/stage.ts";
import type { CueLights } from "./cue-lights.ts";
import { readScene } from "../../../core/stage-read.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { t } from "../../../core/i18n.ts";

const HISTORY = 200;

/**
 * `move` is a drag in progress: the timeline moves the clip itself, and the history waits for the end.
 * `light` is the features of the lights that came in.
 */
export type Change = "select" | "layers" | "cues" | "rows" | "move" | "duration" | "saved" | "light";

/** The scene that the page edits. Each change goes to the player at once. Only `write` changes the file. */
export class Editor {
  /** `null` for a scene with no track. */
  readonly track: Track | null;
  readonly id: string;
  readonly data: Scene;
  readonly music: Music;
  readonly library: Library;
  selected: string | null = null;
  /** The lights of the room and their features, in a `cues` scene. */
  lights: CueLights | null = null;
  private readonly listeners = new Set<(change: Change) => void>();
  private sending = false;
  private again = false;
  /** The scene as the file holds it. */
  private stored: string;
  /** The duration in the file: the player reads it at a load. */
  storedDuration: number | undefined;
  /** The scene at the last entry of the history. */
  private last: string;
  private readonly past: string[] = [];
  private readonly future: string[] = [];
  /** The writes of the file, one at a time: a write of the lenses and a Save must not cross. */
  private writes: Promise<void> = Promise.resolve();

  constructor(track: Track | null, id: string, data: Scene, music: Music, library: Library) {
    this.track = track;
    this.id = id;
    this.data = data;
    this.music = music;
    this.library = library;
    this.stored = JSON.stringify(data);
    this.storedDuration = data.duration;
    this.last = this.stored;
  }

  get duration(): number {
    if (this.track === null) return this.data.duration ?? this.music.duration;
    return this.music.duration || this.track.duration;
  }

  get trackId(): string | null {
    return this.track?.id ?? null;
  }

  get dirty(): boolean {
    return JSON.stringify(this.data) !== this.stored;
  }

  on(listener: (change: Change) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  emit(change: Change): void {
    for (const listener of this.listeners) listener(change);
  }

  select(id: string | null): void {
    this.selected = id;
    this.emit("select");
  }

  layer(id: string | null = this.selected): Layer | undefined {
    return this.data.layers.find((layer) => layer.id === id);
  }

  /** The scene holds cues, not layers. */
  get cues(): boolean {
    return this.data.mode === "cues";
  }

  /** The list of the cues. A `cues` scene with no list gets one. */
  cueList(): Cue[] {
    this.data.cues ??= [];
    return this.data.cues;
  }

  cue(id: string | null = this.selected): Cue | undefined {
    return this.data.cues?.find((cue) => cue.id === id);
  }

  /** The rows of the scene. A scene with no `rows` has one row per layer or cue, which keeps a row that `rows` does not list. */
  rows(): Row[] {
    const rows = [...(this.data.rows ?? [])];
    for (const item of [...this.data.layers, ...(this.data.cues ?? [])]) {
      if (!rows.some((row) => row.id === item.row)) rows.push({ id: item.row, label: item.row });
    }
    // An empty scene gets a row to add the first clip to. It reaches the file with that clip.
    return rows.length > 0 ? rows : [{ id: "row-1", label: t("stage.row", { n: "1" }) }];
  }

  /** The effect of `ref` (`<module id>/<effect id>`), or `undefined` when the library does not hold it. */
  effect(ref: string): Effect | undefined {
    return effectOf(this.library, ref);
  }

  effects(): [string, string][] {
    return this.library.effects.flatMap((m) => m.effects.map((e): [string, string] => [`${m.id}/${e.id}`, `${e.name} (${m.name})`]));
  }

  newId(): string {
    const [prefix, list] = this.cues ? ["c", this.cueList()] : ["l", this.data.layers];
    let n = list.length + 1;
    while (list.some((item) => item.id === `${prefix}${n}`)) n += 1;
    return `${prefix}${n}`;
  }

  /** Take `data` as the file and the start of the history, for a change that keeps what the scene plays. */
  rebase(): void {
    this.stored = JSON.stringify(this.data);
    this.last = this.stored;
  }

  /** Call after each edit of `data`. */
  changed(change: Change = "layers"): void {
    if (change !== "move") this.commit();
    this.emit(change);
    void this.live();
  }

  undo(): void {
    this.step(this.past, this.future);
  }

  redo(): void {
    this.step(this.future, this.past);
  }

  async write(): Promise<void> {
    await this.queue(async () => {
      const copy = structuredClone(this.data);
      await saveScene(this.trackId, this.id, copy);
      this.stored = JSON.stringify(copy);
      this.storedDuration = copy.duration;
    });
    this.emit("saved");
  }

  /** Write `lenses` into the file at once, without the other edits of the page. The history does not hold them. */
  async writeLenses(lenses: Record<string, Lens>): Promise<void> {
    this.data.lenses = lenses;
    await this.queue(async () => {
      const file: Scene = { ...readScene(JSON.parse(this.stored)), lenses };
      await saveScene(this.trackId, this.id, file);
      this.stored = JSON.stringify(file);
    });
  }

  private queue(job: () => Promise<void>): Promise<void> {
    const run = this.writes.then(job);
    this.writes = run.catch(() => {
      // The caller shows the fault. The next write goes on.
    });
    return run;
  }

  private commit(): void {
    const now = JSON.stringify(this.data);
    if (now === this.last) return;
    this.past.push(this.last);
    if (this.past.length > HISTORY) this.past.shift();
    this.future.length = 0;
    this.last = now;
  }

  private step(from: string[], to: string[]): void {
    const text = from.pop();
    if (text === undefined) return;
    to.push(this.last);
    this.last = text;
    const { duration, lenses } = this.data;
    for (const key of Object.keys(this.data)) Reflect.deleteProperty(this.data, key);
    Object.assign(this.data, JSON.parse(text));
    // The lenses are written apart, and an undo keeps them.
    if (lenses) this.data.lenses = lenses;
    else delete this.data.lenses;
    if (!this.layer() && !this.cue()) this.selected = null;
    this.emit(this.data.duration === duration ? "rows" : "duration");
    void this.live();
  }

  /** One request at a time: the edits made during a request go in the next one. */
  private async live(): Promise<void> {
    if (this.sending) {
      this.again = true;
      return;
    }
    this.sending = true;
    try {
      await liveScene(this.data);
    } catch (error) {
      faultToast(error, t("stage.scene.live.failed"));
    } finally {
      this.sending = false;
      if (this.again) {
        this.again = false;
        void this.live();
      }
    }
  }

  /** Send the scene of the page to the player, after a load that read the file. */
  async resend(): Promise<void> {
    if (this.dirty) await liveScene(this.data);
  }
}

export function fades(layer: Layer): [number, number] {
  const fade = layer.fade ?? 1;
  return typeof fade === "number" ? [fade, fade] : fade;
}

export const span = (layer: Layer, duration: number): [number, number] => [layer.from ?? 0, layer.to ?? duration];
