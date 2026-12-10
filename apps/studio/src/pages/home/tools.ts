import { SEARCH, SUN, icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { fill, range } from "../../components/range/range.ts";
import { t } from "../../core/i18n.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";

export function toolButton(path: string, label: string): HTMLButtonElement {
  const button = element("button", "icon-button home-tool");
  button.type = "button";
  button.setAttribute("aria-label", label);
  button.append(icon(path));
  tooltip(button, label);
  return button;
}

/** Esc and a click outside `wrap` run `close`. The function that it returns stops the watch. */
function dismiss(wrap: HTMLElement, close: () => void): () => void {
  const outside = (event: Event): void => {
    if (event.target instanceof Node && !wrap.contains(event.target)) close();
  };
  const key = (event: KeyboardEvent): void => {
    if (event.key === "Escape") close();
  };
  document.addEventListener("pointerdown", outside, true);
  wrap.addEventListener("keydown", key);
  return () => {
    document.removeEventListener("pointerdown", outside, true);
    wrap.removeEventListener("keydown", key);
  };
}

/** The field stays open while it holds a query. */
export function search(find: (query: string) => void): HTMLElement {
  const wrap = element("div", "home-search");
  const button = toolButton(SEARCH, t("home.search.open"));
  const input = element("input", "");
  input.type = "search";
  input.placeholder = t("home.search");
  input.setAttribute("aria-label", t("home.search"));
  input.hidden = true;
  let stop: (() => void) | null = null;
  const open = (on: boolean): void => {
    input.hidden = !on;
    button.hidden = on;
    wrap.classList.toggle("open", on);
    stop?.();
    stop = null;
    if (!on) return;
    input.focus();
    stop = dismiss(wrap, () => {
      if (input.value === "") open(false);
    });
  };
  button.addEventListener("click", () => {
    open(true);
  });
  input.addEventListener("input", () => {
    find(input.value.trim().toLowerCase());
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    input.value = "";
    find("");
    open(false);
    button.focus();
  });
  wrap.append(button, input);
  return wrap;
}

/** `level` gives the start value, in percent. */
/** A button that opens a slider under it. */
export interface Slide {
  icon: string;
  label: string;
  min: number;
  max: number;
  step: number;
  /** The value when the slider opens. */
  read: () => number;
  /** The text beside the slider. */
  text: (value: number) => string;
  /** At each move of the knob. */
  input?: (value: number) => void;
  /** When the knob is let go. */
  change?: (value: number) => void;
}

export function slide(spec: Slide): HTMLElement {
  const wrap = element("div", "home-bright");
  const button = toolButton(spec.icon, spec.label);
  button.setAttribute("aria-expanded", "false");
  const pop = element("div", "home-bright-pop");
  pop.hidden = true;
  const slider = range("home-bright-range", spec.label);
  slider.min = String(spec.min);
  slider.max = String(spec.max);
  slider.step = String(spec.step);
  const value = element("span", "home-bright-value");
  const draw = (): void => {
    value.textContent = spec.text(Number(slider.value));
    fill(slider);
  };
  slider.addEventListener("input", () => {
    draw();
    spec.input?.(Number(slider.value));
  });
  slider.addEventListener("change", () => {
    spec.change?.(Number(slider.value));
  });
  let stop: (() => void) | null = null;
  const open = (on: boolean): void => {
    pop.hidden = !on;
    button.setAttribute("aria-expanded", String(on));
    stop?.();
    stop = null;
    if (!on) return;
    slider.value = String(spec.read());
    draw();
    slider.focus();
    stop = dismiss(wrap, () => {
      open(false);
    });
  };
  button.addEventListener("click", () => {
    open(button.getAttribute("aria-expanded") !== "true");
  });
  pop.append(slider, value);
  wrap.append(button, pop);
  return wrap;
}

export function brightness(level: () => number, dim: (percent: number) => void): HTMLElement {
  return slide({ icon: SUN, label: t("home.level"), min: 1, max: 100, step: 1, read: level, text: (value) => `${value}%`, input: dim });
}
