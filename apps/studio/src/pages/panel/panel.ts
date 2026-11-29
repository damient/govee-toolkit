import "./panel.css";
import { type Found, devices } from "../../core/api.ts";
import { type Status, apply, status } from "../../core/control.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { POWER } from "../home/card.ts";
import { SUN, icon } from "../../components/icon/icon.ts";
import { clamp } from "../../core/math.ts";
import { element } from "../../core/dom.ts";
import { latest } from "../../core/latest.ts";
import { server } from "../../core/prefs.ts";

/** The desktop app sends it each time that it shows the panel. */
export const SHOWN = "studio:panel";

interface Light {
  found: Found;
  state: Status | null;
}

function summary(lights: Light[]): string {
  const on = lights.filter((light) => light.state?.on === true).length;
  if (lights.length === 1) return t(on === 1 ? "panel.one.on" : "panel.one.off");
  return t("panel.count", { count: String(lights.length), on: String(on) });
}

function mean(lights: Light[]): number {
  const levels = lights.flatMap((light) => (light.state?.on === true && light.state.brightness !== null ? [light.state.brightness] : []));
  return levels.length > 0 ? Math.round(levels.reduce((sum, level) => sum + level, 0) / levels.length) : 100;
}

/** The lights that take one level share one request. A light that is off or has no brightness stays out. */
async function dim(lights: Light[], percent: number): Promise<void> {
  const groups = new Map<number, Light[]>();
  for (const light of lights) {
    const range = light.state?.on === true ? light.state.range : null;
    if (range === null || range === undefined) continue;
    const level = clamp(percent, range);
    groups.set(level, [...(groups.get(level) ?? []), light]);
  }
  await Promise.all([...groups].map(([level, members]) => apply(members.map((light) => light.found.id), { brightness: level })));
}

function powerButton(text: string, on: boolean, run: (on: boolean) => void): HTMLButtonElement {
  const button = element("button", on ? "button primary" : "button");
  button.type = "button";
  button.append(icon(POWER), text);
  button.addEventListener("click", () => {
    run(on);
  });
  return button;
}

function header(count: HTMLElement): HTMLElement {
  const head = element("header", "panel-head");
  const brand = element("span", "dots");
  brand.setAttribute("aria-hidden", "true");
  brand.append(element("i", ""), element("i", ""), element("i", ""));
  head.append(brand, element("h1", "panel-title wordmark", "Studio"), count);
  return head;
}

function levelSlider(lights: () => Light[], fail: (failure: unknown) => void): { node: HTMLElement; set(percent: number): void } {
  const slider = element("input", "panel-range");
  slider.type = "range";
  slider.min = "1";
  slider.max = "100";
  slider.setAttribute("aria-label", t("panel.level"));
  const value = element("span", "panel-value");
  const draw = (): void => {
    value.textContent = `${slider.value}%`;
  };
  const send = latest((percent: number) => dim(lights(), percent), fail);
  slider.addEventListener("input", () => {
    draw();
    send(Number(slider.value));
  });
  const node = element("div", "panel-level");
  node.append(icon(SUN), slider, value);
  return {
    node,
    set(percent) {
      slider.value = String(percent);
      draw();
    },
  };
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
      count.textContent = summary(lights);
    }, fail);
  };
  const buttons = element("div", "panel-power");
  buttons.append(powerButton(t("panel.on"), true, power), powerButton(t("panel.off"), false, power));
  const slider = levelSlider(() => lights, fail);
  const open = element("a", "panel-open", t("panel.open"));
  open.href = "/open";
  const controls = element("div", "panel-controls");
  controls.append(buttons, slider.node);
  root.replaceChildren(header(count), controls, open);
  const refresh = (): void => {
    dismiss?.();
    read().then((list) => {
      lights = list;
      controls.hidden = list.length === 0;
      count.textContent = list.length === 0 ? t("panel.none") : summary(list);
      slider.set(mean(list));
    }, fail);
  };
  addEventListener(SHOWN, refresh);
  // The desktop app loads the panel at launch, hidden. A read then would make
  // macOS ask for the local network before the welcome does: the panel reads
  // the lights when it shows.
  controls.hidden = true;
  if (server()?.desktop === null || server()?.desktop === undefined) refresh();
}
