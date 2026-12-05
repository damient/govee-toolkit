import type { Change } from "../../../core/control.ts";
import type { Shown } from "../../../core/shown.ts";
import type { LightScene, SceneTone } from "../../../core/light-scenes.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

/** The color choices of the scene that plays. */
export interface TonePane {
  node: HTMLElement;
  /** Shows the choices of `scene`, and hides the pane for a scene with none or for `undefined`. */
  draw(scene: LightScene | undefined): void;
}

/**
 * How the scene tab plays a scene: `send` with a color choice, `play` with the choice that the scene holds. `hold`
 * keeps the choice of the scene that the light shows, and gives its code, or `null` when the light shows no scene.
 */
interface Sender {
  hueOf: (code: number) => number;
  hold: (shown: Shown | null) => string | null;
  send: (scene: LightScene, hue: number) => void;
  play: (scene: LightScene) => void;
}

/** The panel keeps the color choice of each scene while it is open. */
export function sceneSender(run: (change: Change) => Promise<void>, fail: (failure: unknown) => void): Sender {
  const hues = new Map<number, number>();
  const hueOf = (code: number): number => hues.get(code) ?? 0;
  const hold = (shown: Shown | null): string | null => {
    if (shown?.kind !== "scene") return null;
    if (/^\d+$/u.test(shown.code)) hues.set(Number(shown.code), shown.hue);
    return shown.code;
  };
  const send = (scene: LightScene, hue: number): void => {
    hues.set(scene.code, hue);
    const change: Change = scene.tones.length > 0 ? { scene: String(scene.code), hue } : { scene: String(scene.code) };
    run(change).catch(fail);
  };
  const play = (scene: LightScene): void => {
    send(scene, hueOf(scene.code));
  };
  return { hueOf, hold, send, play };
}

function toneButton(tone: SceneTone, place: number, pick: (hue: number) => void): HTMLButtonElement {
  const button = element("button", "panel-tone");
  button.type = "button";
  button.dataset["hue"] = String(tone.hue);
  button.setAttribute("aria-label", t("panel.scene.tone", { n: String(place + 1) }));
  const dots = element("span", "panel-tone-dots");
  for (const color of tone.colors) {
    const dot = element("span", "panel-tone-dot");
    dot.style.background = color;
    dots.append(dot);
  }
  button.append(element("span", "panel-tone-place", String(place + 1)), dots);
  button.addEventListener("click", () => {
    pick(tone.hue);
  });
  return button;
}

/** Scrolls the grid, and only the grid, to `button`. The grid shows part of the choices. */
function reveal(grid: HTMLElement, button: HTMLElement): void {
  // A pane that the panel did not attach yet has no box.
  requestAnimationFrame(() => {
    const box = grid.getBoundingClientRect();
    const item = button.getBoundingClientRect();
    if (item.top < box.top || item.bottom > box.bottom) grid.scrollTop += item.top - box.top - (box.height - item.height) / 2;
  });
}

/**
 * `hueOf` gives the choice that a scene plays, and `pick` plays a choice of the scene on the pane. The pane sticks to
 * the bottom of the panel, so a long list of scenes leaves it in view.
 */
export function tonePane(hueOf: (code: number) => number, pick: (scene: LightScene, hue: number) => void): TonePane {
  const node = element("div", "panel-music-controls panel-scene-tones");
  const grid = element("div", "panel-tone-grid");
  const field = element("div", "panel-field");
  field.append(element("span", "panel-label", t("panel.scene.tones")), grid);
  node.append(field);
  node.hidden = true;
  let drawn: LightScene | undefined;
  const press = (): void => {
    const hue = drawn === undefined ? null : String(hueOf(drawn.code));
    for (const button of grid.querySelectorAll<HTMLButtonElement>(".panel-tone"))
      button.setAttribute("aria-pressed", String(button.dataset["hue"] === hue));
    const pressed = grid.querySelector<HTMLButtonElement>('.panel-tone[aria-pressed="true"]');
    if (pressed !== null) reveal(grid, pressed);
  };
  const draw = (scene: LightScene | undefined): void => {
    node.hidden = scene === undefined || scene.tones.length === 0;
    // A list read again gives new objects, whose tones can differ from the kept list.
    if (scene !== undefined && scene !== drawn) {
      grid.replaceChildren(
        ...scene.tones.map((tone, place) =>
          toneButton(tone, place, (hue) => {
            pick(scene, hue);
            press();
          }),
        ),
      );
    }
    drawn = scene;
    press();
  };
  return { node, draw };
}
