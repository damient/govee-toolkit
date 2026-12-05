import { type EffectState, frameControls, startState, transferControls } from "./music-controls.ts";
import { type MusicChange, type MusicEffect, type MusicFeatures, effectName } from "../../../core/music.ts";
import type { Change } from "../../../core/control.ts";
import type { Marks, Shown } from "../../../core/shown.ts";
import { MUSIC, icon } from "../../../components/icon/icon.ts";
import { clamp } from "../../../core/math.ts";
import { element } from "../../../core/dom.ts";
import { slider } from "./fields.ts";
import type { Tab } from "./tabs.ts";
import { t } from "../../../core/i18n.ts";

/** The sensitivity that the core sends when the caller gives none. */
const SENSITIVITY = 50;

/** `show` presses the effect that the light plays, or none. It sends nothing. */
export interface MusicTab extends Tab, Marks {}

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

function change(effect: MusicEffect, state: EffectState, sensitivity: number | null): MusicChange {
  const music: MusicChange = { effect: effect.code };
  if (sensitivity !== null) music.sensitivity = sensitivity;
  const controls = effect.controls;
  if (controls.kind === "transfer") {
    music.colors = state.colors;
    music.params = state.params;
    return music;
  }
  if (controls.color && state.color !== null) music.color = state.color;
  if (controls.soft !== null) music.soft = state.soft;
  return music;
}

function sensitivityRow(music: MusicFeatures, level: number | null, set: (value: number) => void): HTMLElement | null {
  if (music.sensitivity === null) return null;
  const name = t("panel.music.sensitivity");
  return slider(name, name, music.sensitivity, level, set).row;
}

interface Pane {
  node: HTMLElement;
  /** Shows the controls of `effect`, and hides the pane for `undefined`. A second call for the same effect keeps them. */
  draw(effect: MusicEffect | undefined): void;
}

/**
 * The controls of the effect that plays, under `lead`. A control picked with no effect would send nothing. The pane
 * sticks to the bottom of the panel, so a long list of effects leaves it in view.
 */
function pane(
  lead: HTMLElement | null,
  stateOf: (effect: MusicEffect) => EffectState,
  resend: () => void,
  failed: (failure: unknown) => void,
): Pane {
  const node = element("div", "panel-music-controls");
  let drawn: number | null = null;
  const draw = (effect: MusicEffect | undefined): void => {
    node.hidden = effect === undefined;
    if (effect === undefined || drawn === effect.code) return;
    drawn = effect.code;
    const spec = effect.controls;
    const state = stateOf(effect);
    node.replaceChildren(
      ...(lead === null ? [] : [lead]),
      ...(spec.kind === "frame"
        ? frameControls(spec, state, resend, failed)
        : transferControls(spec, state, resend, failed)),
    );
  };
  return { node, draw };
}

/**
 * `playing` is the code of the effect that the server sent last. `apply` keeps one request in flight. `failed` shows a
 * failed save of the favorite colors.
 */
export function musicTab(
  music: MusicFeatures,
  playing: number | null,
  apply: (change: Change) => void,
  failed: (failure: unknown) => void,
): MusicTab {
  const node = element("div", "panel-pane");
  const grid = element("div", "panel-scene-grid panel-music-grid");
  const states = new Map<number, EffectState>();
  let sensitivity = music.sensitivity === null ? null : clamp(SENSITIVITY, music.sensitivity);
  let now = playing;
  const effectOf = (code: number | null): MusicEffect | undefined =>
    music.effects.find((effect) => effect.code === code);
  const stateOf = (effect: MusicEffect): EffectState => {
    const kept = states.get(effect.code) ?? startState(effect.controls);
    states.set(effect.code, kept);
    return kept;
  };
  // The panel marks the effect that the light took, with `show`.
  const play = (code: number): void => {
    const effect = effectOf(code);
    if (effect) apply({ music: change(effect, stateOf(effect), sensitivity) });
  };
  const resend = (): void => {
    if (now !== null) play(now);
  };
  const controls = pane(sensitivityRow(music, sensitivity, (value) => {
    sensitivity = value;
    resend();
  }), stateOf, resend, failed);
  const press = (): void => {
    for (const button of grid.querySelectorAll<HTMLButtonElement>(".panel-music"))
      button.setAttribute("aria-pressed", String(button.dataset["code"] === String(now)));
    controls.draw(effectOf(now));
  };
  grid.append(...music.effects.map((effect, place) => effectButton(effect, place, play)));
  node.append(grid, controls.node);
  press();
  const show = (shown: Shown | null): void => {
    now = shown?.kind === "music" ? shown.code : null;
    press();
  };
  return { id: "music", icon: MUSIC, label: t("panel.tab.music"), node, show };
}
