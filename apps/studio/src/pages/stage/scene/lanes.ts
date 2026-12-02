// The fixed lanes of the timeline: the ruler, and the level of the audio with
// a mark at the start of each section of the music.

import type { Editor } from "./edit.ts";
import type { Scale } from "./clips.ts";
import { clockText } from "./clock.ts";
import { element } from "../../../core/dom.ts";
import { tooltip } from "../../../components/tooltip/tooltip.ts";

/** A canvas wider than this fails in some engines. */
export const MAX_PX = 30_000;
const STEPS = [1, 2, 5, 10, 15, 30, 60, 120];
const TICK_PX = 64;
const AUDIO_PX = 48;

export function row(label: string | HTMLElement, lane: HTMLElement, className = ""): HTMLElement {
  const node = element("div", `tl-row ${className}`);
  const head = typeof label === "string" ? element("div", "tl-label", label) : label;
  node.append(head, lane);
  return node;
}

/** A label cell around `node`: the cell hides the playhead under it. */
export function cell(node: HTMLElement): HTMLElement {
  const box = element("div", "tl-label");
  box.append(node);
  return box;
}

export function ruler(editor: Editor, scale: Scale): HTMLElement {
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
export function audio(editor: Editor, scale: Scale, color: string): HTMLElement {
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
