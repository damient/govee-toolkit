// The timeline: the ruler, the level of the audio with a mark at the start of
// each section of the music, then one row of clips per row of the scene.
// A scene with no track has no sections and no audio.

import { type Scale, addRow, mark, rows } from "./clips.ts";
import { type Clock, clockText, seekTo } from "./clock.ts";
import type { Editor } from "./edit.ts";
import { PLUS, icon } from "../../../components/icon/icon.ts";
import { tooltip } from "../../../components/tooltip/tooltip.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

/** A canvas wider than this fails in some engines. */
const MAX_PX = 30_000;
const STEPS = [1, 2, 5, 10, 15, 30, 60, 120];
const TICK_PX = 64;
const AUDIO_PX = 48;

function row(label: string | HTMLElement, lane: HTMLElement, className = ""): HTMLElement {
  const node = element("div", `tl-row ${className}`);
  const head = typeof label === "string" ? element("div", "tl-label", label) : label;
  node.append(head, lane);
  return node;
}

/** A label cell around `node`: the cell hides the playhead under it. */
function cell(node: HTMLElement): HTMLElement {
  const box = element("div", "tl-label");
  box.append(node);
  return box;
}

function ruler(editor: Editor, scale: Scale): HTMLElement {
  const lane = element("div", "tl-lane tl-ruler");
  const step = STEPS.find((s) => s * scale.pps >= TICK_PX) ?? 300;
  for (let s = 0; s <= editor.duration; s += step) {
    const tick = element("span", "tl-tick", clockText(s));
    tick.style.left = `${s * scale.pps}px`;
    lane.append(tick);
  }
  return lane;
}

/** The highest `rms` value under each column of pixels, and a mark at the start of each section. */
function audio(editor: Editor, scale: Scale, color: string): HTMLElement {
  const lane = element("div", "tl-lane tl-audio");
  const canvas = element("canvas", "tl-wave");
  const width = Math.min(MAX_PX, Math.ceil(editor.duration * scale.pps));
  canvas.width = width;
  canvas.height = AUDIO_PX;
  const ctx = canvas.getContext("2d");
  const { rms, fps } = editor.music;
  if (ctx && rms.length > 0) {
    ctx.fillStyle = color;
    for (let x = 0; x < width; x += 1) {
      const a = Math.floor((x / scale.pps) * fps);
      const b = Math.max(a + 1, Math.floor(((x + 1) / scale.pps) * fps));
      let peak = 0;
      for (let i = a; i < b && i < rms.length; i += 1) peak = Math.max(peak, rms[i] ?? 0);
      const h = (peak / 255) * AUDIO_PX;
      ctx.fillRect(x, (AUDIO_PX - h) / 2, 1, Math.max(1, h));
    }
  }
  lane.append(canvas);
  for (const section of editor.music.sections) {
    const flag = element("span", "tl-section");
    flag.style.left = `${section.start * scale.pps}px`;
    tooltip(flag, `${clockText(section.start)} - ${section.label}`);
    lane.append(flag);
  }
  return lane;
}

export interface Timeline {
  root: HTMLElement;
  /** Move the playhead to `at` seconds. `follow` scrolls to keep it in view. */
  playhead: (at: number, follow: boolean) => void;
}

const GUTTER = 120;

class Line {
  readonly root = element("section", "stage-timeline");
  private readonly scroll = element("div", "tl-scroll");
  private readonly content = element("div", "tl-content");
  private readonly head = element("div", "tl-playhead");
  private readonly scale: Scale = { pps: 0 };
  private readonly editor: Editor;
  private readonly clock: Clock;
  /** The pointer holds the playhead: the clock does not move it. */
  dragging = false;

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
    const music = editor.track === null ? [] : [row(t("stage.audio"), audio(editor, scale, wave))];
    this.content.replaceChildren(
      row("", ruler(editor, scale), "tl-top"),
      ...music,
      ...rows(editor, scale).map(([label, lane]) => row(label, lane)),
      row(cell(plus), element("div", "tl-lane")),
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

  /** The time under the pointer, in the song. */
  private timeAt(clientX: number): number {
    const at = (clientX - this.content.getBoundingClientRect().left - GUTTER) / this.scale.pps;
    return Math.max(0, Math.min(this.editor.duration, at));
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
      target.setPointerCapture(event.pointerId);
      this.dragging = true;
      document.body.classList.add("tl-scrubbing");
      this.playhead(this.timeAt(event.clientX), false);
      const move = (next: PointerEvent): void => {
        this.playhead(this.timeAt(next.clientX), false);
      };
      const end = (last: PointerEvent): void => {
        target.removeEventListener("pointermove", move);
        document.body.classList.remove("tl-scrubbing");
        // The playhead stays at the drop until the player answers: the clock still holds the old time.
        void seekTo(this.clock, this.editor, this.timeAt(last.clientX)).finally(() => {
          this.dragging = false;
        });
      };
      target.addEventListener("pointermove", move, { signal });
      target.addEventListener("pointerup", end, { once: true, signal });
      target.addEventListener("pointercancel", end, { once: true, signal });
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
      const at = x / this.scale.pps;
      this.scale.pps = Math.max(2, Math.min(this.most, this.scale.pps * Math.exp(-event.deltaY * 0.002)));
      this.draw();
      scroll.scrollLeft = at * this.scale.pps - (x - scroll.scrollLeft);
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
    } else if ((change === "layers" || change === "rows") && line.ready) line.draw();
  });
  signal.addEventListener("abort", off);
  return {
    root: line.root,
    playhead: (at, follow) => {
      if (!line.dragging) line.playhead(at, follow);
    },
  };
}
