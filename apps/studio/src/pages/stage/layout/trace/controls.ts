// The sliders of the trace. Each one waits for the hand to rest before it asks the server again.

import { fill, range } from "../../../../components/range/range.ts";
import { line } from "../../../../components/line/line.ts";
import { help } from "../../../../components/help/help.ts";
import { element } from "../../../../core/dom.ts";
import { MAIN } from "../lens.ts";
import { t } from "../../../../core/i18n.ts";

/** The pause after the last move of a slider, in ms, before the server works again. */
const REST = 300;

interface Spec {
  label: string;
  hint: string;
  min: number;
  max: number;
  step: number;
  value: number;
  show: (v: number) => string;
  change: (v: number) => void;
}

function slider(spec: Spec): { node: HTMLElement; set: (v: number) => void } {
  const input = range("", spec.label);
  Object.assign(input, { min: String(spec.min), max: String(spec.max), step: String(spec.step), value: String(spec.value) });
  const out = element("output", "trace-value", spec.show(spec.value));
  fill(input);
  let timer = 0;
  input.addEventListener("input", () => {
    const v = Number(input.value);
    fill(input);
    out.textContent = spec.show(v);
    clearTimeout(timer);
    timer = window.setTimeout(() => {
      spec.change(v);
    }, REST);
  });
  const set = (v: number): void => {
    input.value = String(v);
    fill(input);
    out.textContent = spec.show(v);
  };
  return { node: line(spec.label, input, out, help(spec.hint)), set };
}

const percent = (v: number): string => `${String(Math.round(v * 100))}%`;
const zoom = (mm: number): string => `${String(mm)} mm (${String(Math.round((mm / MAIN) * 10) / 10)}×)`;
const marks = (v: number): string => (v === 0 ? t("stage.trace.marks.off") : t("stage.trace.marks.every", { n: String(v) }));

export interface Tune {
  brightness: number;
  color: number;
  focal: number;
  /** A white LED every this many LEDs, 0 for none. */
  every: number;
}

export const TUNE: Tune = { brightness: 0.5, color: 0.4, focal: MAIN, every: 20 };

/** The marks on the light, before the photo. */
export function marksControl(tune: Tune, relight: () => void): HTMLElement {
  return slider({ label: t("stage.trace.marks"), hint: t("stage.trace.marks.help"), min: 0, max: 50, step: 5, value: tune.every, show: marks, change: (v) => {
    tune.every = v;
    relight();
  } }).node;
}

export function controls(tune: Tune, detect: () => void, solve: () => void): { node: HTMLElement; setFocal: (mm: number) => void } {
  const node = element("div", "trace-controls");
  const brightness = slider({ label: t("stage.trace.brightness"), hint: t("stage.trace.brightness.help"), min: 0.1, max: 1, step: 0.05, value: tune.brightness, show: percent, change: (v) => {
    tune.brightness = v;
    detect();
  } });
  const color = slider({ label: t("stage.trace.color"), hint: t("stage.trace.color.help"), min: 0, max: 1, step: 0.05, value: tune.color, show: percent, change: (v) => {
    tune.color = v;
    detect();
  } });
  const focal = slider({ label: t("stage.trace.focal"), hint: t("stage.trace.focal.help"), min: 10, max: 120, step: 1, value: tune.focal, show: zoom, change: (v) => {
    tune.focal = v;
    solve();
  } });
  node.append(brightness.node, color.node, focal.node);
  return { node, setFocal: focal.set };
}
