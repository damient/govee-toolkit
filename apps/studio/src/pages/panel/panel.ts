import "./panel.css";
import { type Found, devices, labelOf } from "../../core/api.ts";
import { type Status, apply, byLevel, meanLevel, status } from "../../core/control.ts";
import { failedToasts, faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { POWER, REFRESH, SUN, icon } from "../../components/icon/icon.ts";
import { clamp } from "../../core/math.ts";
import { element } from "../../core/dom.ts";
import { fill, range as rangeInput } from "../../components/range/range.ts";
import { latest } from "../../core/latest.ts";
import { panelColor } from "./color.ts";
import { panelScenes } from "./scenes.ts";
import { playerBar } from "../../shell/player.ts";

/** The desktop app sends it each time that it shows the panel. */
export const SHOWN = "studio:panel";

export interface Light {
  found: Found;
  state: Status | null;
}

function summary(lights: Light[]): string {
  const connected = lights.filter((light) => light.state !== null).length;
  return connected === 1 ? t("panel.connected.one") : t("panel.connected", { count: String(connected) });
}

const lightName = (lights: Light[]) => (id: string): string => nameOf(lights, id);

/** As on Home, a toast names each light that failed. */
async function dim(lights: Light[], percent: number): Promise<void> {
  const groups = byLevel(lights, (light) => {
    const range = light.state?.on === true ? light.state.range : null;
    return range === null || range === undefined ? null : clamp(percent, range);
  });
  await Promise.all(
    [...groups].map(async ([level, members]) => {
      const answers = await apply(members.map((light) => light.found.id), { brightness: level });
      for (const light of members) {
        const answer = answers.find((one) => one.id === light.found.id);
        if (answer?.ok === true && light.state) light.state.brightness = level;
        else if (answer?.offline === true) light.state = null;
      }
      failedToasts(answers.filter((answer) => answer.offline !== true), lightName(lights));
    }),
  );
}

/** A light that did not answer stays out: it would fail after a scan. */
async function switchAll(lights: Light[], on: boolean): Promise<void> {
  const reached = lights.filter((light) => light.state !== null);
  if (reached.length === 0) return;
  const answers = await apply(reached.map((light) => light.found.id), { power: on });
  for (const light of reached) {
    if (answers.find((answer) => answer.id === light.found.id)?.ok === true && light.state) light.state.on = on;
  }
  failedToasts(answers, lightName(lights));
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

/** `answered` runs at once, then at each answer. */
async function read(signal: AbortSignal, answered: (lights: Light[]) => void): Promise<void> {
  const lights: Light[] = (await devices()).map((found) => ({ found, state: null }));
  if (signal.aborted) return;
  answered(lights);
  await Promise.all(
    lights.map(async (light) => {
      light.state = await status(light.found.id, false, signal).catch(() => null);
      if (!signal.aborted) answered(lights);
    }),
  );
}

function nameOf(lights: Light[], id: string): string {
  const found = lights.find((light) => light.found.id === id)?.found;
  return found === undefined ? id : labelOf(found);
}

/** The desktop app reads the height of the content from the title of the page and sizes the window to it. */
function reportHeight(root: HTMLElement): void {
  const report = (): void => {
    let height = 0;
    // A hidden child measures 0.
    for (const child of root.children) if (child instanceof HTMLElement) height += child.offsetHeight;
    document.title = String(Math.ceil(height));
  };
  const observer = new ResizeObserver(report);
  for (const child of root.children) observer.observe(child);
}

function build(root: HTMLElement, nodes: HTMLElement[]): void {
  root.replaceChildren();
  playerBar(root);
  root.append(...nodes);
  reportHeight(root);
}

/** A light that does not answer holds a connection, so each call cancels the reads of the last call. */
function rereader(run: (signal: AbortSignal) => Promise<void>, fail: (failure: unknown) => void, again: HTMLButtonElement): () => void {
  let reading = new AbortController();
  return () => {
    reading.abort();
    const mine = new AbortController();
    reading = mine;
    again.disabled = true;
    run(mine.signal)
      .catch((failure: unknown) => {
        if (!mine.signal.aborted) fail(failure);
      })
      .finally(() => {
        if (reading === mine) again.disabled = false;
      });
  };
}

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
    switchAll(lights, on).catch(fail);
  };
  const slider = levelSlider(() => lights, fail);
  const color = panelColor(() => lights, fail);
  slider.node.append(color.button);
  const controls = element("div", "panel-controls");
  controls.append(powerButtons(power), slider.node, color.box);
  const again = element("button", "icon-button panel-refresh");
  const scenes = panelScenes((id) => nameOf(lights, id));
  build(root, [controls, scenes.node, empty, footer(again, count)]);
  const show = (list: Light[] | null): void => {
    controls.hidden = list === null || list.length === 0;
    empty.hidden = list === null || list.length > 0;
    count.hidden = list === null || list.length === 0;
    if (list !== null && list.length > 0) count.textContent = summary(list);
  };
  const answered = (list: Light[]): void => {
    lights = list;
    show(list);
    color.draw();
    slider.set(meanLevel(list.map((light) => light.state)));
  };
  const reread = rereader((signal) => read(signal, answered), fail, again);
  const refresh = (): void => {
    dismiss?.();
    scenes.load();
    reread();
  };
  again.addEventListener("click", refresh);
  addEventListener(SHOWN, () => {
    color.close();
    refresh();
  });
  show(null);
  refresh();
}
