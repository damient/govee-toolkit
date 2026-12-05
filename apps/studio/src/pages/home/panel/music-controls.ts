import {
  type FrameControls,
  type MusicChoice,
  type MusicParam,
  type TransferControls,
  localName,
} from "../../../core/music.ts";
import { BASE, ColorPart, WHITE } from "./color.ts";
import { CLOSE, PLUS, SPARKLES, icon } from "../../../components/icon/icon.ts";
import { slider, switchRow } from "./fields.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";
import { tooltip } from "../../../components/tooltip/tooltip.ts";

/** What the controls of one effect send with it. */
export interface EffectState {
  /** A frame effect. `null`: the light picks the colors. */
  color: string | null;
  /** A frame effect. */
  soft: boolean;
  /** A transfer effect. */
  colors: string[];
  /** A transfer effect, by `control`. */
  params: Record<string, number>;
}

export function startState(controls: FrameControls | TransferControls): EffectState {
  if (controls.kind === "frame") return { color: null, soft: false, colors: [], params: {} };
  const params = Object.fromEntries(controls.params.map((param) => [param.control, param.default]));
  return {
    color: null,
    soft: false,
    colors: [...controls.colors.default],
    params,
  };
}

const hex = (packed: number): string => `#${packed.toString(16).padStart(6, "0")}`;

function labeled(text: string, ...children: HTMLElement[]): HTMLElement {
  const field = element("div", "panel-field");
  field.append(element("span", "panel-label", text), ...children);
  return field;
}

function choiceRow(text: string, options: MusicChoice[], value: number, change: (value: number) => void): HTMLElement {
  const group = element("div", "seg");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", text);
  const name = `music-${String(Math.random()).slice(2)}`;
  for (const option of options) {
    const label = element("label", "");
    const input = element("input", "");
    input.type = "radio";
    input.name = name;
    input.checked = option.value === value;
    input.addEventListener("change", () => {
      change(option.value);
    });
    label.append(input, localName(option.names));
    group.append(label);
  }
  return labeled(text, group);
}

/** A color part with no swatch pressed until a pick. */
function colorPart(start: string, pick: (hex: string) => void, failed: (failure: unknown) => void): ColorPart {
  return new ColorPart(start, pick, failed, null, false, BASE, false);
}

/** A round button before the swatches: while it is pressed, the light picks the colors. */
function autoColor(state: EffectState, resend: () => void, failed: (failure: unknown) => void): HTMLElement {
  const auto = element("button", "panel-auto");
  auto.type = "button";
  auto.append(icon(SPARKLES));
  auto.setAttribute("aria-label", t("panel.music.auto"));
  auto.setAttribute("aria-pressed", String(state.color === null));
  tooltip(auto, t("panel.music.auto"));
  const part = colorPart(
    state.color ?? BASE[0] ?? WHITE,
    (picked) => {
      state.color = picked;
      auto.setAttribute("aria-pressed", "false");
      resend();
    },
    failed,
  );
  if (state.color !== null) part.show(state.color);
  auto.addEventListener("click", () => {
    state.color = null;
    part.clear();
    auto.setAttribute("aria-pressed", "true");
    resend();
  });
  part.prepend(auto);
  return labeled(t("panel.color"), part.node);
}

export function frameControls(
  controls: FrameControls,
  state: EffectState,
  resend: () => void,
  failed: (failure: unknown) => void,
): HTMLElement[] {
  const rows: HTMLElement[] = [];
  const soft = controls.soft;
  if (soft !== null)
    rows.push(
      choiceRow(localName(soft.names), soft.options, state.soft ? 1 : 0, (value) => {
        state.soft = value === 1;
        resend();
      }),
    );
  if (controls.color) rows.push(autoColor(state, resend, failed));
  return rows;
}

function paramRow(
  param: MusicParam,
  state: EffectState,
  resend: () => void,
  failed: (failure: unknown) => void,
): HTMLElement {
  const text = localName(param.names);
  const value = state.params[param.control] ?? param.default;
  const set = (next: number): void => {
    state.params[param.control] = next;
    resend();
  };
  if (param.kind === "switch") {
    const toggle = switchRow(text, value === 1, (on) => {
      toggle.set(on);
      set(on ? 1 : 0);
    });
    return toggle.row;
  }
  if (param.kind === "choice") return choiceRow(text, param.options, value, set);
  if (param.kind === "rgb") {
    const part = colorPart(
      hex(value),
      (picked) => {
        set(Number.parseInt(picked.slice(1), 16));
      },
      failed,
    );
    part.show(hex(value));
    return labeled(text, part.node);
  }
  return slider(text, text, [param.min, param.max], value, set).row;
}

function chip(color: string, pressed: boolean, select: () => void): HTMLButtonElement {
  const button = element("button", "panel-swatch");
  button.type = "button";
  button.style.background = color;
  button.setAttribute("aria-label", t("panel.pick", { color }));
  button.setAttribute("aria-pressed", String(pressed));
  button.addEventListener("click", select);
  return button;
}

/** A round button with `path` as its icon and `text` as its name and tooltip. */
function roundButton(path: string, text: string, click: () => void): HTMLButtonElement {
  const button = element("button", "panel-auto");
  button.type = "button";
  button.append(icon(path));
  button.setAttribute("aria-label", text);
  tooltip(button, text);
  button.addEventListener("click", click);
  return button;
}

/** `button` with a cross at its corner, as a favorite of the Color tab. */
function removable(button: HTMLButtonElement, remove: () => void): HTMLElement {
  const wrap = element("span", "panel-favorite");
  const cross = element("button", "panel-remove");
  cross.type = "button";
  cross.setAttribute("aria-label", t("panel.music.remove"));
  cross.append(icon(CLOSE));
  cross.addEventListener("click", remove);
  wrap.append(button, cross);
  return wrap;
}

/** A press outside `field` and Esc call `close` while `open` holds. Esc then leaves the panel open. */
function dismiss(field: HTMLElement, open: () => boolean, close: () => void): void {
  const watch = (event: Event): void => {
    if (!field.isConnected) {
      document.removeEventListener("pointerdown", watch, true);
      document.removeEventListener("keydown", watch, true);
      return;
    }
    if (!open()) return;
    if (event instanceof KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
    } else if (event.target instanceof Node && field.contains(event.target)) return;
    close();
  };
  document.addEventListener("pointerdown", watch, true);
  document.addEventListener("keydown", watch, true);
}

/** The field of the color list: the chips, and under them the bubble that holds `picker`. */
function framed(picker: HTMLElement): { field: HTMLElement; row: HTMLElement; bubble: HTMLElement } {
  const row = element("div", "panel-swatches");
  const bubble = element("div", "panel-bubble");
  bubble.append(picker);
  const field = labeled(t("panel.colors"), row, bubble);
  field.classList.add("panel-music-colors");
  return { field, row, bubble };
}

/** Point the arrow of `bubble` at the middle of `anchor`, once the row is laid out. */
function aim(field: HTMLElement, anchor: Element | undefined, bubble: HTMLElement): void {
  requestAnimationFrame(() => {
    if (!anchor) return;
    const box = anchor.getBoundingClientRect();
    bubble.style.setProperty("--arrow", `${box.left + box.width / 2 - field.getBoundingClientRect().left}px`);
  });
}

/** The color list of a transfer: a chip per color. A press on a chip opens the picker in a bubble under it. */
function colorList(
  [fewest, most]: [number, number],
  state: EffectState,
  resend: () => void,
  failed: (failure: unknown) => void,
): HTMLElement {
  let [at, open] = [0, false];
  const part = colorPart(
    state.colors[0] ?? WHITE,
    (picked) => {
      state.colors[at] = picked;
      draw();
      resend();
    },
    failed,
  );
  const { field, row, bubble } = framed(part.node);
  const select = (index: number, show: boolean): void => {
    at = Math.min(index, state.colors.length - 1);
    open = show;
    part.show(state.colors[at] ?? WHITE);
    draw();
  };
  const draw = (): void => {
    const chips = state.colors.map((color, index) => {
      const button = chip(color, open && index === at, () => {
        select(index, !(open && index === at));
      });
      if (!open || index !== at || state.colors.length <= fewest) return button;
      return removable(button, () => {
        state.colors.splice(index, 1);
        select(at, false);
        resend();
      });
    });
    const add = roundButton(PLUS, t("panel.music.add"), () => {
      state.colors.push(state.colors[at] ?? WHITE);
      select(state.colors.length - 1, true);
      resend();
    });
    row.replaceChildren(...chips, ...(state.colors.length < most ? [add] : []));
    bubble.hidden = !open;
    if (open) aim(field, row.children[at], bubble);
  };
  dismiss(field, () => open, () => { select(at, false); });
  select(0, false);
  return field;
}

export function transferControls(
  controls: TransferControls,
  state: EffectState,
  resend: () => void,
  failed: (failure: unknown) => void,
): HTMLElement[] {
  const rows = controls.params.map((param) => paramRow(param, state, resend, failed));
  // An effect with a color control of its own shows that control alone, and sends the default list.
  if (!controls.params.some((param) => param.kind === "rgb"))
    rows.push(colorList(controls.colors.range, state, resend, failed));
  return rows;
}
