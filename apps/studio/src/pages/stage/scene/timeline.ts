// The timeline: the ruler, the sections of the music, the level of the
// audio, then one row of clips per row of the scene.

import { type Scale, addRow, mark, rows } from "./clips.ts";
import { type Clock, clockText, seekTo } from "./clock.ts";
import type { Editor } from "./edit.ts";
import { PLUS, icon } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

/** A canvas wider than this fails in some engines. */
const MAX_PX = 30_000;
const STEPS = [1, 2, 5, 10, 15, 30, 60, 120];
const TICK_PX = 64;
const AUDIO_PX = 32;

function row(label: string | HTMLElement, lane: HTMLElement, className = ""): HTMLElement {
  const node = element("div", `tl-row ${className}`);
  const head = typeof label === "string" ? element("div", "tl-label", label) : label;
  node.append(head, lane);
  return node;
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

function sections(editor: Editor, scale: Scale): HTMLElement {
  const lane = element("div", "tl-lane tl-sections");
  for (const section of editor.music.sections) {
    const part = element("span", "tl-section", section.label);
    part.title = `${section.label} ${clockText(section.start)}`;
    part.style.left = `${section.start * scale.pps}px`;
    part.style.width = `${Math.max(1, (section.end - section.start) * scale.pps)}px`;
    lane.append(part);
  }
  return lane;
}

/** The highest `rms` value under each column of pixels. */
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

  constructor(editor: Editor, clock: Clock, transport: HTMLElement) {
    this.editor = editor;
    this.clock = clock;
    this.root.style.setProperty("--tl-gutter", `${GUTTER}px`);
    this.scroll.append(this.content);
    this.root.append(transport, this.scroll);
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
    this.content.replaceChildren(
      row("", ruler(editor, scale), "tl-top"),
      row(t("stage.sections"), sections(editor, scale)),
      row(t("stage.audio"), audio(editor, scale, wave)),
      ...rows(editor, scale).map(([label, lane]) => row(label, lane)),
      row(plus, element("div", "tl-lane")),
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

  /** A click on the ruler, the sections or the audio moves the player there. */
  seekOnClick(signal: AbortSignal): void {
    this.content.addEventListener("pointerdown", (event) => {
      if (!(event.target instanceof Element) || event.target.closest(".tl-ruler, .tl-sections, .tl-audio") === null) return;
      const lane = event.target.closest(".tl-lane");
      if (!lane) return;
      const at = (event.clientX - lane.getBoundingClientRect().left) / this.scale.pps;
      this.playhead(at, false);
      void seekTo(this.clock, this.editor, at);
    }, { signal });
  }

  /** Ctrl or Cmd and the wheel zoom about the pointer. */
  zoomOnWheel(signal: AbortSignal): void {
    const { scroll } = this;
    scroll.addEventListener("wheel", (event) => {
      if (!event.ctrlKey && !event.metaKey) return;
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

export function timeline(editor: Editor, clock: Clock, transport: HTMLElement, signal: AbortSignal): Timeline {
  const line = new Line(editor, clock, transport);
  line.seekOnClick(signal);
  line.zoomOnWheel(signal);
  line.observe(signal);
  const off = editor.on((change) => {
    if (change === "select") line.mark();
    else if ((change === "layers" || change === "rows") && line.ready) line.draw();
  });
  signal.addEventListener("abort", off);
  return {
    root: line.root,
    playhead: (at, follow) => {
      line.playhead(at, follow);
    },
  };
}
