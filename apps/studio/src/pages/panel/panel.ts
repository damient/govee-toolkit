import "./panel.css";
import { type Found, devices } from "../../core/api.ts";
import { type Status, apply, byLevel, meanLevel, status } from "../../core/control.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { POWER } from "../home/card.ts";
import { REFRESH, SUN, icon } from "../../components/icon/icon.ts";
import { clamp } from "../../core/math.ts";
import { element } from "../../core/dom.ts";
import { fill, range as rangeInput } from "../../components/range/range.ts";
import { latest } from "../../core/latest.ts";

/** The desktop app sends it each time that it shows the panel. */
export const SHOWN = "studio:panel";

interface Light {
  found: Found;
  state: Status | null;
}

/** A light is connected when it answered the last read. */
function summary(lights: Light[]): string {
  const connected = lights.filter((light) => light.state !== null).length;
  return connected === 1 ? t("panel.connected.one") : t("panel.connected", { count: String(connected) });
}

/** A light that is off or has no brightness stays out. */
async function dim(lights: Light[], percent: number): Promise<void> {
  const groups = byLevel(lights, (light) => {
    const range = light.state?.on === true ? light.state.range : null;
    return range === null || range === undefined ? null : clamp(percent, range);
  });
  await Promise.all([...groups].map(([level, members]) => apply(members.map((light) => light.found.id), { brightness: level })));
}

function powerButtons(run: (on: boolean) => void): HTMLElement {
  const node = element("div", "panel-power");
  node.append(powerButton(t("panel.off"), false, run), powerButton(t("panel.on"), true, run));
  return node;
}

function powerButton(text: string, on: boolean, run: (on: boolean) => void): HTMLButtonElement {
  const button = element("button", on ? "button panel-on" : "button");
  button.type = "button";
  if (on) button.append(icon(POWER));
  button.append(text);
  button.addEventListener("click", () => {
    run(on);
  });
  return button;
}

function levelSlider(lights: () => Light[], fail: (failure: unknown) => void): { node: HTMLElement; set(percent: number): void } {
  const slider = rangeInput("panel-range", t("panel.level"));
  slider.min = "1";
  slider.max = "100";
  const send = latest((percent: number) => dim(lights(), percent), fail);
  slider.addEventListener("input", () => {
    fill(slider);
    send(Number(slider.value));
  });
  const node = element("div", "panel-level");
  node.append(icon(SUN), slider);
  return {
    node,
    set(percent) {
      slider.value = String(percent);
      fill(slider);
    },
  };
}

/** `again` reads the lights again. */
function footer(again: HTMLButtonElement, count: HTMLElement): HTMLElement {
  again.type = "button";
  again.setAttribute("aria-label", t("panel.refresh"));
  again.append(icon(REFRESH));
  const open = element("a", "panel-open", t("panel.open"));
  open.href = "/open";
  const node = element("footer", "panel-foot");
  node.append(again, count, open);
  return node;
}

async function read(): Promise<Light[]> {
  const list = await devices();
  const states = await Promise.all(list.map((found) => status(found.id).catch(() => null)));
  return list.map((found, index) => ({ found, state: states[index] ?? null }));
}

/** The view of the menu bar panel of the desktop app: power and brightness for every light. */
export function panel(root: HTMLElement): void {
  root.className = "panel";
  const count = element("p", "panel-count");
  const empty = element("p", "panel-empty", t("panel.none"));
  let lights: Light[] = [];
  let dismiss: (() => void) | null = null;
  const fail = (failure: unknown): void => {
    dismiss?.();
    dismiss = faultToast(failure);
  };
  const power = (on: boolean): void => {
    dismiss?.();
    apply(lights.map((light) => light.found.id), { power: on }).then((answers) => {
      for (const light of lights) {
        if (answers.find((answer) => answer.id === light.found.id)?.ok === true && light.state) light.state.on = on;
      }
    }, fail);
  };
  const slider = levelSlider(() => lights, fail);
  const controls = element("div", "panel-controls");
  controls.append(powerButtons(power), slider.node);
  const again = element("button", "icon-button panel-refresh");
  root.replaceChildren(controls, empty, footer(again, count));
  const show = (list: Light[] | null): void => {
    controls.hidden = list === null || list.length === 0;
    empty.hidden = list === null || list.length > 0;
    count.hidden = list === null || list.length === 0;
    if (list !== null && list.length > 0) count.textContent = summary(list);
  };
  const refresh = (): void => {
    dismiss?.();
    again.disabled = true;
    read()
      .then((list) => {
        lights = list;
        show(list);
        slider.set(meanLevel(list.map((light) => light.state)));
      }, fail)
      .finally(() => {
        again.disabled = false;
      });
  };
  again.addEventListener("click", refresh);
  addEventListener(SHOWN, refresh);
  show(null);
  refresh();
}
