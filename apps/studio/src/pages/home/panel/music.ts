import { type MusicChange, type MusicEffect, type MusicFeatures, effectName } from "../../../core/music.ts";
import type { Change } from "../../../core/control.ts";
import type { Marks, Shown } from "../../../core/shown.ts";
import { MUSIC, icon } from "../../../components/icon/icon.ts";
import { BASE } from "./color.ts";
import { slider, switchRow } from "./fields.ts";
import type { Tab } from "./tabs.ts";
import { clamp } from "../../../core/math.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

/** The sensitivity that the core sends when the caller gives none. */
const SENSITIVITY = 50;

/** `show` presses the effect that the light plays, or none. It sends nothing. */
export interface MusicTab extends Tab, Marks {}

/** What the controls of the tab send with the next effect. */
interface Picked {
  effect: number | null;
  sensitivity: number | null;
  /** `null`: the light picks the colors. */
  color: string | null;
}

function effectButton(effect: MusicEffect, place: number, play: (code: number) => void): HTMLButtonElement {
  const button = element("button", "panel-scene panel-music");
  const name = effectName(effect) ?? t("panel.music.effect", { n: String(place + 1) });
  const disc = element("span", "panel-music-icon");
  disc.append(icon(MUSIC));
  button.append(disc, element("span", "panel-scene-name", name));
  button.type = "button";
  button.title = name;
  button.dataset["code"] = String(effect.code);
  button.addEventListener("click", () => {
    play(effect.code);
  });
  return button;
}

function swatches(pick: (hex: string) => void): HTMLElement {
  const row = element("div", "panel-swatches");
  for (const hex of BASE) {
    const button = element("button", "panel-swatch");
    button.type = "button";
    button.style.background = hex;
    button.dataset["color"] = hex;
    button.setAttribute("aria-label", t("panel.pick", { color: hex }));
    button.addEventListener("click", () => {
      pick(hex);
    });
    row.append(button);
  }
  return row;
}

/** The colors row: a switch for the colors of the light, and the swatches while it is off. */
function colorRows(picked: Picked, resend: () => void): HTMLElement[] {
  const row = swatches((hex) => {
    picked.color = hex;
    mark();
    resend();
  });
  const mark = (): void => {
    for (const button of row.querySelectorAll<HTMLButtonElement>(".panel-swatch"))
      button.setAttribute("aria-pressed", String(button.dataset["color"] === picked.color));
  };
  row.hidden = true;
  const auto = switchRow(t("panel.music.auto"), true, (on) => {
    auto.set(on);
    row.hidden = on;
    picked.color = on ? null : (picked.color ?? BASE[0] ?? null);
    mark();
    resend();
  });
  return [auto.row, row];
}

/** `playing` is the code of the effect that the server sent last. `apply` keeps one request in flight. */
export function musicTab(music: MusicFeatures, playing: number | null, apply: (change: Change) => void): MusicTab {
  const node = element("div", "panel-pane panel-scenes");
  const picked: Picked = { effect: null, sensitivity: null, color: null };
  const grid = element("div", "panel-scene-grid panel-music-grid");
  let now = playing;
  const press = (): void => {
    for (const button of grid.querySelectorAll<HTMLButtonElement>(".panel-music"))
      button.setAttribute("aria-pressed", String(button.dataset["code"] === String(now)));
  };
  // The panel marks the effect that the light took, with `show`.
  const play = (effect: number): void => {
    const change: MusicChange = { effect };
    if (picked.sensitivity !== null) change.sensitivity = picked.sensitivity;
    if (picked.color !== null) change.color = picked.color;
    apply({ music: change });
  };
  const resend = (): void => {
    if (now !== null) play(now);
  };
  grid.append(...music.effects.map((effect, place) => effectButton(effect, place, play)));
  node.append(grid);
  if (music.sensitivity !== null) {
    const bounds = music.sensitivity;
    picked.sensitivity = clamp(SENSITIVITY, bounds);
    const name = t("panel.music.sensitivity");
    const level = slider(name, name, bounds, picked.sensitivity, (value) => {
      picked.sensitivity = value;
      resend();
    });
    node.append(level.row);
  }
  if (music.color) node.append(...colorRows(picked, resend));
  press();
  const show = (shown: Shown | null): void => {
    now = shown?.kind === "music" ? shown.code : null;
    press();
  };
  return { id: "music", icon: MUSIC, label: t("panel.tab.music"), node, show };
}
