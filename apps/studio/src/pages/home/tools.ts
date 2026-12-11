import { SEARCH, SUN, icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { fill, range } from "../../components/range/range.ts";
import { t } from "../../core/i18n.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
import { bubble, unpop } from "../../components/popover/popover.ts";

/** The bar of a phone puts the tools in a list of options. */
const PHONE = matchMedia("(max-width: 700px)");

/** A bubble at `anchor` goes in the list of options, when that list is open. */
export const inList = (anchor: HTMLElement): boolean => PHONE.matches && anchor.closest(".home-end.open") !== null;

/** The list of options of a phone shows `label` beside the icon: the tooltip shows on a wider screen only. */
export function toolButton(path: string, label: string): HTMLButtonElement {
  const button = element("button", "icon-button home-tool");
  button.type = "button";
  button.setAttribute("aria-label", label);
  button.append(icon(path), element("span", "home-tool-text", label));
  tooltip(button, label, () => !PHONE.matches);
  return button;
}

/** Esc and a click outside `wrap` and outside a popover run `close`. The function that it returns stops the watch. */
export function dismiss(wrap: HTMLElement, close: () => void): () => void {
  const outside = (event: Event): void => {
    const target = event.target;
    if (!(target instanceof Element) || wrap.contains(target) || target.closest(".popover") !== null) return;
    close();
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

/** The field opens in a bubble. The query stays when the bubble closes, and the button stays lit while it holds one. */
export function search(find: (query: string) => void): HTMLButtonElement {
  const button = toolButton(SEARCH, t("home.search.open"));
  button.setAttribute("aria-expanded", "false");
  const node = element("div", "home-search");
  const input = element("input", "");
  input.type = "search";
  input.placeholder = t("home.search");
  input.setAttribute("aria-label", t("home.search"));
  input.addEventListener("input", () => {
    const query = input.value.trim().toLowerCase();
    button.classList.toggle("on", query !== "");
    find(query);
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") unpop(button);
  });
  node.append(input);
  button.addEventListener("click", () => {
    if (unpop(button)) return;
    bubble({ anchor: button, node, inline: inList(button) });
    input.focus();
  });
  return button;
}

/** A button that opens a slider in a bubble. */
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

export function slide(spec: Slide): HTMLButtonElement {
  const button = toolButton(spec.icon, spec.label);
  button.setAttribute("aria-expanded", "false");
  const node = element("div", "home-slide");
  const slider = range("home-slide-range", spec.label);
  slider.min = String(spec.min);
  slider.max = String(spec.max);
  slider.step = String(spec.step);
  const value = element("span", "home-slide-value");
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
  node.append(slider, value);
  button.addEventListener("click", () => {
    if (unpop(button)) return;
    slider.value = String(spec.read());
    draw();
    bubble({ anchor: button, node, inline: inList(button) });
    slider.focus();
  });
  return button;
}

export function brightness(level: () => number, dim: (percent: number) => void): HTMLButtonElement {
  return slide({ icon: SUN, label: t("home.tool.level"), min: 1, max: 100, step: 1, read: level, text: (value) => `${value}%`, input: dim });
}
