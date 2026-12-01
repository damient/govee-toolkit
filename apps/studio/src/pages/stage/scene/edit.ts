import { type Effect, type Layer, type Library, type Music, type Row, type Scene, type Track, liveScene, saveScene } from "../../../core/stage.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { t } from "../../../core/i18n.ts";

const SAVE_MS = 400;
const RETRY_MS = 1000;

/** `move` is a drag in progress: the timeline moves the clip itself. `duration` changes the length of a scene with no track. */
export type Change = "select" | "layers" | "rows" | "move" | "duration";

/** The scene that the page edits. Each change goes to the player at once, and to the file 400 ms after the last one. */
export class Editor {
  /** `null` for a scene with no track. */
  readonly track: Track | null;
  readonly id: string;
  readonly data: Scene;
  readonly music: Music;
  readonly library: Library;
  selected: string | null = null;
  private readonly listeners = new Set<(change: Change) => void>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private sending = false;
  private again = false;

  constructor(track: Track | null, id: string, data: Scene, music: Music, library: Library) {
    this.track = track;
    this.id = id;
    this.data = data;
    this.music = music;
    this.library = library;
  }

  get duration(): number {
    if (this.track === null) return this.data.duration ?? this.music.duration;
    return this.music.duration || this.track.duration;
  }

  get trackId(): string | null {
    return this.track?.id ?? null;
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

  /** The rows of the scene. A scene with no `rows` has one row per layer, and a layer keeps a row that `rows` does not list. */
  rows(): Row[] {
    const rows = [...(this.data.rows ?? [])];
    for (const layer of this.data.layers) {
      if (!rows.some((row) => row.id === layer.row)) rows.push({ id: layer.row, label: layer.row });
    }
    // An empty scene gets a row to add the first clip to. It reaches the file with that clip.
    return rows.length > 0 ? rows : [{ id: "row-1", label: t("stage.row", { n: "1" }) }];
  }

  /** The effect of `ref` (`<module id>/<effect id>`), or `undefined` when the library does not hold it. */
  effect(ref: string): Effect | undefined {
    const [module, id] = ref.split("/");
    return this.library.effects.find((m) => m.id === module)?.effects.find((e) => e.id === id);
  }

  /** Every effect of the library, as `[ref, name]`. */
  effects(): [string, string][] {
    return this.library.effects.flatMap((m) => m.effects.map((e): [string, string] => [`${m.id}/${e.id}`, `${e.name} (${m.name})`]));
  }

  newId(): string {
    let n = this.data.layers.length + 1;
    while (this.data.layers.some((layer) => layer.id === `l${n}`)) n += 1;
    return `l${n}`;
  }

  /** Call after each edit of `data`. */
  changed(change: Change = "layers"): void {
    this.emit(change);
    void this.live();
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.save(true), SAVE_MS);
  }

  /** Write a change that waits. The page calls it when it goes. */
  flush(): void {
    if (this.timer === undefined) return;
    clearTimeout(this.timer);
    void this.save(false);
  }

  /** Write the scene now. The player reads the file at the next load. */
  async write(): Promise<void> {
    clearTimeout(this.timer);
    this.timer = undefined;
    await saveScene(this.trackId, this.id, structuredClone(this.data));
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

  private async save(retry: boolean): Promise<void> {
    this.timer = undefined;
    try {
      await saveScene(this.trackId, this.id, structuredClone(this.data));
    } catch (error) {
      if (retry) {
        this.timer = setTimeout(() => void this.save(false), RETRY_MS);
        return;
      }
      faultToast(error, t("stage.scene.save.failed"));
    }
  }
}

/** `fade` as `[in, out]`. The default is 1 s each way. */
export function fades(layer: Layer): [number, number] {
  const fade = layer.fade ?? 1;
  return typeof fade === "number" ? [fade, fade] : fade;
}

export const span = (layer: Layer, duration: number): [number, number] => [layer.from ?? 0, layer.to ?? duration];
