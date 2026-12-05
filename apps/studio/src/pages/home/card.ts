import "../../components/light/light.css";
import { NONE, type Outcome, type Status, apply, applyOne, status } from "../../core/control.ts";
import { type Found, labelOf } from "../../core/api.ts";
import { lightFault } from "../../components/fault/fault.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { familyIcon } from "../../components/family/family.ts";
import { latest } from "../../core/latest.ts";
import { loading } from "../../components/loading/loading.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
import { icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { statusMark } from "../../components/light/mark.ts";
import { white } from "../../components/light/white.ts";
import { clamp } from "../../core/math.ts";
import { range as rangeInput } from "../../components/range/range.ts";
import { bands, iconGradient } from "./swatch.ts";
import { sceneIcon } from "../../core/light-scenes.ts";

export const POWER = "M7 6a7.75 7.75 0 1 0 10 0M12 4v8";
/** What a click on a card leaves to the element itself. */
const CONTROLS = "button, input, [tabindex]";

function shown(state: Status): string | null {
  if (state.on !== true) return null;
  if (state.kelvin !== null && state.kelvin > 0) return white(state.kelvin);
  const hex = state.color?.replace(/^#/u, "").toLowerCase() ?? "000000";
  return hex === "000000" ? null : `#${hex}`;
}


export interface PowerButton {
  button: HTMLButtonElement;
  set: (on: boolean) => void;
}

/** The button stays disabled until `press` settles. */
export function powerButton(name: string, press: (wanted: boolean) => Promise<void>, spinner = false): PowerButton {
  const button = element("button", "home-power");
  button.type = "button";
  button.append(icon(POWER));
  const tip = tooltip(button, "");
  const set = (on: boolean): void => {
    const label = t(on ? "home.light.off" : "home.light.on", { name });
    button.setAttribute("aria-pressed", String(on));
    button.setAttribute("aria-label", label);
    tip(label);
  };
  button.addEventListener("click", () => {
    const wanted = button.getAttribute("aria-pressed") !== "true";
    button.disabled = true;
    if (spinner) button.replaceChildren(loading({ size: "s" }));
    void press(wanted).finally(() => {
      button.disabled = false;
      if (spinner) button.replaceChildren(icon(POWER));
    });
  });
  return { button, set };
}

export interface CardEvents {
  /** After each change of state. */
  changed(): void;
  /** A click on a light that answered. */
  open(card: HomeCard): void;
  /** The user turned the light on, from the card or from its panel. */
  turnedOn(): void;
  /** Cancels the reads of the light when the page closes. */
  signal: AbortSignal;
}

/** The card asks the light for its state when it is made. */
export class HomeCard {
  readonly found: Found;
  readonly node = element("article", "light-card home-card");
  private readonly slot = element("span", "home-slot");
  /** On the icon: green when the light answers, gray when it does not. */
  private readonly dot = element("span", "home-dot");
  private readonly tip: (text: string) => void;
  private readonly level: HTMLInputElement;
  private readonly swatch = element("span", "home-swatch");
  /** Closes the error toast of this light. */
  private dismiss: (() => void) | null = null;
  readonly name: string;
  private readonly title = element("button", "light-title home-open");
  private readonly events: CardEvents;
  private readonly power: PowerButton;
  /** `null` until the light answers, and while it does not answer. */
  private state: Status | null = null;
  /** The colors of the last drawing that Studio sent, one per LED. A solid color sets it back to `null`. */
  private drawing: string[] | null = null;
  /** Sends the level while the knob moves. */
  private readonly send = latest(
    async (level: number) => {
      await applyOne(this.found.id, { brightness: level });
      this.dimmed(level);
    },
    (failure) => {
      this.fail(failure);
    },
  );

  constructor(found: Found, events: CardEvents) {
    this.found = found;
    this.events = events;
    this.name = labelOf(found);
    this.power = this.powerButton();
    this.title.type = "button";
    this.title.textContent = this.name;
    this.title.disabled = true;
    this.title.setAttribute("aria-label", t("home.light.open", { name: this.name }));
    this.title.addEventListener("click", () => {
      this.events.open(this);
    });
    // A slider drag ends its click on the card, and the power button swaps its icon before the click.
    let fromControl = false;
    this.node.addEventListener("pointerdown", (event) => {
      fromControl = event.composedPath().some((item) => item instanceof Element && item.matches(CONTROLS));
    });
    this.node.addEventListener("click", (event) => {
      const control =
        fromControl || event.composedPath().some((item) => item instanceof Element && item.matches(CONTROLS));
      fromControl = false;
      if (!control && this.state !== null) this.events.open(this);
    });
    const top = element("div", "light-top home-top");
    const shape = element("span", "light-icon");
    this.dot.tabIndex = 0;
    this.dot.setAttribute("role", "img");
    this.dot.setAttribute("aria-label", t("light.checking"));
    this.tip = tooltip(this.dot, t("light.checking"));
    shape.append(familyIcon(found.family), this.dot);
    const text = element("div", "home-text");
    text.append(this.title, element("span", "home-sku", found.sku ?? ""));
    top.append(shape, text, this.slot);
    this.level = rangeInput("home-level range-bar", t("home.light.level", { name: this.name }));
    this.level.hidden = true;
    this.level.addEventListener("input", () => {
      this.send(Number(this.level.value));
    });
    this.swatch.append(this.level);
    this.node.append(top, this.swatch);
    void this.read();
  }

  private powerButton(): PowerButton {
    const press = (wanted: boolean): Promise<void> =>
      apply([this.found.id], { power: wanted }).then(
        ([answer]) => {
          if (answer) this.powered(answer, wanted);
        },
        (failure: unknown) => {
          this.fail(failure);
        },
      );
    return powerButton(this.name, press, true);
  }

  /** Never rejects. With `share`, the other pages get the state that the light answers. */
  read(share = false): Promise<void> {
    this.slot.replaceChildren(statusMark(t("light.checking"), loading({ size: "s" })));
    return status(this.found.id, share, this.events.signal).then(
      (answer) => {
        this.settle(answer);
      },
      () => {
        this.settle(null);
      },
    );
  }

  /** Show `percent` in the range of the light and answer that level. `null` when the light is off or has no brightness. */
  aim(percent: number): number | null {
    const range = this.state?.on === true ? this.state.range : null;
    if (range === null || range === undefined) return null;
    const level = clamp(Math.round(percent), range);
    this.level.value = String(level);
    return level;
  }

  dimmed(level: number): void {
    this.clear();
    if (this.state) this.state = { ...this.state, brightness: level };
  }

  /** The power state, or `null` while it is not known. */
  on(): boolean | null {
    return this.state?.on ?? null;
  }

  /** The state, or `null` while the light does not answer. */
  snapshot(): Status | null {
    return this.state;
  }

  /** Show a change that the panel sent and the light took. */
  update(change: Partial<Status>): void {
    if (this.state === null) return;
    this.state = { ...this.state, ...change };
    this.draw();
    this.events.changed();
  }

  drawingNow(): string[] | null {
    return this.drawing;
  }

  /** `null` when a solid color replaces the drawing. */
  drawn(colors: string[] | null): void {
    this.drawing = colors === null ? null : [...colors];
    this.draw();
  }

  /**
   * Show what `apply` answered to a power change of this light. `wanted` is the state that it
   * asked for. `bar` is `true` for a change
   * from the power button of the bar: any other power on runs `events.turnedOn`.
   */
  powered(answer: Outcome, wanted: boolean, bar = false): void {
    if (answer.ok && wanted && !bar) this.events.turnedOn();
    if (answer.ok) {
      this.clear();
      this.state = {
        brightness: null,
        color: null,
        kelvin: null,
        range: null,
        features: NONE,
        drawing: null,
        scene: null,
        music: null,
        ...this.state,
        on: wanted,
      };
      // A light that is off still reports its color: the state of the last
      // read holds it. A read just after power on can still answer `on: false`.
      this.draw();
    } else {
      this.fail(lightFault(answer.error));
    }
    this.events.changed();
  }

  settle(state: Status | null): void {
    this.state = state;
    if (state !== null) this.drawing = state.drawing;
    this.draw();
    this.events.changed();
  }

  /** `failure` is a fault, or a plain sentence. */
  fail(failure: unknown): void {
    this.draw();
    this.dismiss?.();
    this.dismiss = faultToast(failure, this.name);
  }

  clear(): void {
    this.dismiss?.();
    this.dismiss = null;
  }

  /** The colors of the icon of `scene`, once they load. A failed load keeps the color. */
  private sceneSwatch(scene: string | null): void {
    const url = scene === null ? null : sceneIcon(this.found.id, scene);
    if (url === null) return;
    void iconGradient(url).then((paint) => {
      if (paint !== null && this.state?.scene === scene && this.drawing === null) this.swatch.style.background = paint;
    });
  }

  private draw(): void {
    const state = this.state;
    this.node.classList.toggle("offline", state === null);
    this.node.classList.toggle("lit", state?.on === true);
    const lit = state?.on === true;
    const solid = state === null ? null : shown(state);
    this.swatch.style.background = lit && this.drawing !== null ? bands(this.drawing) : (solid ?? "");
    if (lit && this.drawing === null) this.sceneSwatch(state?.scene ?? null);
    this.level.hidden = (state?.range ?? null) === null;
    const reach = t(state === null ? "light.offline" : "home.light.online");
    this.dot.classList.toggle("online", state !== null);
    this.title.disabled = state === null;
    this.dot.setAttribute("aria-label", reach);
    this.tip(reach);
    if (state === null) {
      this.slot.replaceChildren();
      return;
    }
    if (state.range !== null) {
      const [low, high] = state.range;
      this.level.min = String(low);
      this.level.max = String(high);
      this.level.value = String(clamp(state.brightness ?? high, state.range));
      this.level.disabled = state.on !== true;
    }
    this.power.set(state.on === true);
    if (this.power.button.parentNode !== this.slot) this.slot.replaceChildren(this.power.button);
  }
}
