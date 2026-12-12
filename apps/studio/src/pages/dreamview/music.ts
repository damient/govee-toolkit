// The Music mode: the audio source, the effect, the palette, and the bands that the server hears.

import { EFFECTS, type Effect, LIMITS } from "../../core/dreamview.ts";
import type { Sources } from "../../core/dreamview-sources.ts";
import { type Key, t } from "../../core/i18n.ts";
import { changed, model } from "./model.ts";
import { bar, brightnessRow, list, option, percent, row, section, select, slider } from "./fields.ts";
import { CLOSE, PALETTE, PLUS } from "../../components/icon/icon.ts";
import { pickPreset } from "./presets.ts";
import { element } from "../../core/dom.ts";
import { iconButton } from "../../components/button/button.ts";

const BANDS = 48;

const EFFECT_LABELS: Record<Effect, Key> = {
  pulse: "dreamview.effect.pulse",
  level: "dreamview.effect.level",
  flash: "dreamview.effect.flash",
  keys: "dreamview.effect.keys",
  sweep: "dreamview.effect.sweep",
  bloom: "dreamview.effect.bloom",
  glide: "dreamview.effect.glide",
  mosaic: "dreamview.effect.mosaic",
  orbit: "dreamview.effect.orbit",
  sparks: "dreamview.effect.sparks",
  ripple: "dreamview.effect.ripple",
  bounce: "dreamview.effect.bounce",
};

function microphones(devices: Sources["inputs"]): HTMLOptGroupElement {
  const node = element("optgroup", "");
  node.label = t("dreamview.source.inputs");
  const fallback = devices.find((item) => item.default);
  const first =
    fallback === undefined ? t("dreamview.source.default") : `${t("dreamview.source.default")} (${fallback.name})`;
  node.append(option("input:", first), ...devices.map((item) => option(`input:${item.id}`, item.name)));
  return node;
}

/** The default output is the audio that the computer plays: one option, then the other outputs by name. */
function outputs(devices: Sources["outputs"]): HTMLOptionElement[] {
  const others = devices.filter((item) => !item.default);
  return [option("output:", t("dreamview.source.outputs")), ...others.map((item) => option(`output:${item.id}`, item.name))];
}

/** The value of a source in the select: `kind:id`, with an empty ID for the default device. */
function sourcePicker(found: Sources): HTMLSelectElement {
  const music = model().music;
  const groups = [...outputs(found.outputs), microphones(found.inputs)];
  const fallback = found.outputs.find((item) => item.default)?.id;
  const id = music.source.kind === "output" && music.source.id === fallback ? null : music.source.id;
  const value = `${music.source.kind}:${id ?? ""}`;
  const node = select(t("dreamview.source"), groups, value, (next) => {
    const at = next.indexOf(":");
    const kind = next.slice(0, at) === "input" ? "input" : "output";
    const picked = next.slice(at + 1);
    model().music.source = { kind, id: picked === "" ? null : picked };
    changed();
    node.dispatchEvent(new CustomEvent("source", { bubbles: true }));
  });
  // A device that the computer does not list now stays the choice.
  if (node.value !== value) {
    node.append(option(value, music.source.id ?? value));
    node.value = value;
  }
  return node;
}

function swatch(index: number, draw: () => void): HTMLElement {
  const palette = model().music.palette;
  const box = element("span", "dreamview-swatch");
  const input = element("input", "");
  input.type = "color";
  input.value = palette[index] ?? "#ffffff";
  input.setAttribute("aria-label", t("dreamview.palette.color", { n: String(index + 1) }));
  input.addEventListener("input", () => {
    model().music.palette[index] = input.value;
    changed();
  });
  box.append(input);
  if (palette.length > LIMITS.palette[0]) {
    const remove = iconButton(CLOSE, t("dreamview.palette.remove"));
    remove.addEventListener("click", () => {
      model().music.palette.splice(index, 1);
      changed();
      draw();
    });
    box.append(remove);
  }
  return box;
}

function paletteEditor(): HTMLElement {
  const box = element("span", "dreamview-palette");
  const draw = (): void => {
    const palette = model().music.palette;
    const parts: HTMLElement[] = palette.map((_, index) => swatch(index, draw));
    if (palette.length < LIMITS.palette[1]) {
      const add = iconButton(PLUS, t("dreamview.palette.add"), { round: true });
      add.addEventListener("click", () => {
        palette.push(palette.at(-1) ?? "#ffffff");
        changed();
        draw();
      });
      parts.push(add);
    }
    const ready = iconButton(PALETTE, t("dreamview.palette.presets"), { round: true });
    ready.addEventListener("click", () => {
      void pickPreset(palette.length).then((colors) => {
        if (colors === null) return;
        model().music.palette = colors;
        changed();
        draw();
      });
    });
    parts.push(ready);
    box.replaceChildren(...parts);
  };
  draw();
  return box;
}

const meter = element("div", "dreamview-bands");

/** Draw the bands of the preview. `null` empties the meter. */
export function showBands(bands: number[] | null): void {
  if (meter.childElementCount !== BANDS)
    meter.replaceChildren(...Array.from({ length: BANDS }, () => element("i", "")));
  for (let index = 0; index < BANDS; index += 1) {
    const band = meter.children[index];
    if (band instanceof HTMLElement)
      band.style.setProperty("--level", String(Math.max(0, Math.min(1, bands?.[index] ?? 0))));
  }
}

function level(key: "sensitivity" | "speed", label: Key, hint: Key): HTMLLIElement {
  return row({
    label: t(label),
    hint: t(hint),
    name: key,
    control: slider({
      label: t(label),
      min: 0,
      max: 100,
      step: 1,
      value: model().music[key],
      show: percent,
      change: (value) => {
        model().music[key] = value;
        changed();
      },
    }),
  });
}

/** The bands that the server hears. */
export function bandsView(): HTMLElement {
  showBands(null);
  meter.setAttribute("role", "img");
  meter.setAttribute("aria-label", t("dreamview.bands"));
  return meter;
}

/** The source in one block, the effect and the levels in a Settings block. */
export function musicSection(found: Sources): HTMLElement[] {
  const music = model().music;
  const effect = select(
    t("dreamview.effect"),
    EFFECTS.map((value) => option(value, t(EFFECT_LABELS[value]))),
    music.effect,
    (value) => {
      model().music.effect = EFFECTS.find((item) => item === value) ?? music.effect;
      changed();
    },
  );
  const sourceFault = found.faults.outputs ?? found.faults.inputs;
  const hint = t(sourceFault === undefined ? "dreamview.source.help" : "dreamview.source.fault");
  return [
    bar({ text: t("dreamview.source"), hint }, sourcePicker(found), "source"),
    section(
      "settings",
      t("dreamview.settings"),
      true,
      list(
        row({ label: t("dreamview.effect"), control: effect, name: "effect", inline: true }),
        row({
          label: t("dreamview.palette"),
          hint: t("dreamview.palette.help"),
          control: paletteEditor(),
          name: "palette",
          inline: true,
        }),
        level("sensitivity", "dreamview.sensitivity", "dreamview.sensitivity.help"),
        level("speed", "dreamview.speed", "dreamview.speed.help"),
        brightnessRow(),
      ),
    ),
  ];
}
