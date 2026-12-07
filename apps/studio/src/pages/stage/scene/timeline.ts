// The timeline: the ruler, the level of the audio with a mark at the start of
// each section of the music, then one row of clips per row of the scene.
// A scene with no track has no sections and no audio.

import { pointerDrag } from "./drag.ts";
import { clamp } from "../../../core/math.ts";
import { MAX_PX, audio, cell, row, ruler } from "./lanes.ts";
import { type Scale, addRow, mark, rows } from "./clips.ts";
import { type Clock, seekTo } from "./clock.ts";
import type { Editor } from "./edit.ts";
import { PLUS, icon } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

export interface Timeline {
  root: HTMLElement;
  /** Move the playhead to `at` seconds. `follow` scrolls to keep it in view. */
  playhead: (at: number, follow: boolean) => void;
  /** The time of the playhead, in seconds. A jump that waits for the player counts. */
  time: () => number;
  /** Move the playhead to `at` seconds, and the player after the last jump of a quick series. */
  jump: (at: number) => void;
  /** Multiply the zoom by `factor`, about the playhead. */
  zoom: (factor: number) => void;
  /** The whole scene in the width of the view. */
  fitAll: () => void;
}

const GUTTER = 120;
/** A key held down repeats the jump: the player seeks once, this long after the last one. */
const JUMP_MS = 150;

class Line {
  readonly root = element("section", "stage-timeline");
  private readonly scroll = element("div", "tl-scroll");
  private readonly content = element("div", "tl-content");
  private readonly head = element("div", "tl-playhead");
  private readonly scale: Scale = {
    pps: 0,
    now: () => this.time(),
  };
  private readonly editor: Editor;
  private readonly clock: Clock;
  /** The pointer or a jump holds the playhead: the clock does not move it. */
  dragging = false;
  private pending: number | null = null;
  private timer = 0;
  /** The ruler and the audio lane: they change only with the zoom and the duration. */
  private fixed: { key: string; rows: HTMLElement[] } | null = null;

  constructor(editor: Editor, clock: Clock) {
    this.editor = editor;
    this.clock = clock;
    this.root.style.setProperty("--tl-gutter", `${GUTTER}px`);
    this.scroll.append(this.content);
    this.root.append(this.scroll);
  }

  private get most(): number {
    return MAX_PX / Math.max(1, this.editor.duration);
  }

  /** The whole song in the width of the view. */
  fit(): void {
    const room = Math.max(200, this.scroll.clientWidth - GUTTER);
    this.scale.pps = Math.min(this.most, Math.max(2, room / Math.max(1, this.editor.duration)));
  }

  get ready(): boolean {
    return this.scale.pps > 0;
  }

  draw(): void {
    const { editor, scale } = this;
    const wave = getComputedStyle(this.root).getPropertyValue("--accent-cyan").trim() || "#00c2b5";
    const plus = element("button", "tl-add");
    plus.type = "button";
    plus.append(icon(PLUS), t("stage.row.add"));
    plus.addEventListener("click", () => {
      addRow(editor);
    });
    const key = `${scale.pps} ${editor.duration} ${editor.track === null} ${wave}`;
    if (this.fixed?.key !== key) {
      const music = editor.track === null ? [] : [row(t("stage.audio"), audio(editor, scale, wave))];
      this.fixed = { key, rows: [row("", ruler(editor, scale), "tl-top"), ...music] };
    }
    this.content.replaceChildren(
      ...this.fixed.rows,
      ...rows(editor, scale).map(([label, lane]) => row(label, lane)),
      // The rows of a `cues` scene are the lights of the room.
      ...(editor.cues ? [] : [row(cell(plus), element("div", "tl-lane"))]),
      this.head,
    );
    this.content.style.width = `${GUTTER + editor.duration * scale.pps}px`;
    this.playhead(this.clock.holds(editor) ? this.clock.now() : 0, false);
  }

  playhead(at: number, follow: boolean): void {
    const x = GUTTER + at * this.scale.pps;
    this.head.style.transform = `translateX(${x}px)`;
    if (!follow) return;
    const { scroll } = this;
    if (x < scroll.scrollLeft + GUTTER || x > scroll.scrollLeft + scroll.clientWidth - 40) scroll.scrollLeft = Math.max(0, x - GUTTER - 40);
  }

  time(): number {
    if (this.pending !== null) return this.pending;
    return this.clock.holds(this.editor) ? this.clock.now() : 0;
  }

  jump(at: number): void {
    const target = clamp(at, [0, this.editor.duration]);
    this.pending = target;
    this.dragging = true;
    this.playhead(target, true);
    clearTimeout(this.timer);
    this.timer = window.setTimeout(() => {
      void seekTo(this.clock, this.editor, target).finally(() => {
        if (this.pending !== target) return;
        this.pending = null;
        this.dragging = false;
      });
    }, JUMP_MS);
  }

  /** Forget a jump that waits for the player. */
  cancel(): void {
    clearTimeout(this.timer);
    this.pending = null;
  }

  /** Draw at `pps`, with the time `at` at `offset` pixels from the left of the lanes. */
  private zoomTo(pps: number, at: number, offset: number): void {
    this.scale.pps = clamp(pps, [2, this.most]);
    this.draw();
    this.scroll.scrollLeft = at * this.scale.pps - offset;
  }

  /** The playhead keeps its place in the view, or comes to the middle when it is out of view. */
  zoom(factor: number): void {
    const at = this.time();
    const room = this.scroll.clientWidth - GUTTER;
    let offset = at * this.scale.pps - this.scroll.scrollLeft;
    if (offset < 0 || offset > room) offset = room / 2;
    this.zoomTo(this.scale.pps * factor, at, offset);
  }

  fitAll(): void {
    this.fit();
    this.draw();
    this.scroll.scrollLeft = 0;
  }

  /** The time under the pointer, in the song. */
  private timeAt(clientX: number): number {
    const at = (clientX - this.content.getBoundingClientRect().left - GUTTER) / this.scale.pps;
    return clamp(at, [0, this.editor.duration]);
  }

  /**
   * A press on the playhead, the ruler or the audio drags the playhead.
   * The player seeks once, on release: a seek per move would flood the server.
   */
  dragPlayhead(signal: AbortSignal): void {
    this.content.addEventListener("pointerdown", (event) => {
      if (event.button !== 0 || !(event.target instanceof Element)) return;
      const target = event.target.closest<HTMLElement>(".tl-playhead, .tl-ruler, .tl-audio");
      if (target === null) return;
      event.preventDefault();
      this.cancel();
      this.dragging = true;
      document.body.classList.add("tl-scrubbing");
      this.playhead(this.timeAt(event.clientX), false);
      pointerDrag(target, event, {
        threshold: 0,
        move: (next) => {
          this.playhead(this.timeAt(next.clientX), false);
        },
        end: (_, last) => {
          document.body.classList.remove("tl-scrubbing");
          // The playhead stays at the drop until the player answers: the clock still holds the old time.
          void seekTo(this.clock, this.editor, this.timeAt(last.clientX)).finally(() => {
            this.dragging = false;
          });
        },
      });
    }, { signal });
  }

  /** The wheel zooms about the pointer. Over the names of the rows, a sideways swipe, or Shift and the wheel, it scrolls. */
  zoomOnWheel(signal: AbortSignal): void {
    const { scroll } = this;
    scroll.addEventListener("wheel", (event) => {
      if (event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
      if (event.target instanceof Element && event.target.closest(".tl-label") !== null) return;
      event.preventDefault();
      const x = event.clientX - scroll.getBoundingClientRect().left + scroll.scrollLeft - GUTTER;
      this.zoomTo(this.scale.pps * Math.exp(-event.deltaY * 0.002), x / this.scale.pps, x - scroll.scrollLeft);
    }, { signal, passive: false });
  }

  observe(signal: AbortSignal): void {
    // The first drawing waits for the width of the view.
    const observer = new ResizeObserver(() => {
      if (this.ready) return;
      this.fit();
      this.draw();
    });
    observer.observe(this.scroll);
    signal.addEventListener("abort", () => {
      observer.disconnect();
    });
  }

  mark(): void {
    mark(this.content, this.editor);
  }
}

export function timeline(editor: Editor, clock: Clock, signal: AbortSignal): Timeline {
  const line = new Line(editor, clock);
  line.dragPlayhead(signal);
  line.zoomOnWheel(signal);
  line.observe(signal);
  const off = editor.on((change) => {
    if (change === "select") line.mark();
    else if (change === "duration" && line.ready) {
      line.fit();
      line.draw();
    } else if ((change === "layers" || change === "cues" || change === "rows") && line.ready) line.draw();
  });
  signal.addEventListener("abort", () => {
    off();
    line.cancel();
  });
  return {
    root: line.root,
    playhead: (at, follow) => {
      if (!line.dragging) line.playhead(at, follow);
    },
    time: () => line.time(),
    jump: (at) => {
      line.jump(at);
    },
    zoom: (factor) => {
      line.zoom(factor);
    },
    fitAll: () => {
      line.fitAll();
    },
  };
}
