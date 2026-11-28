import type { Preset } from "../../../core/presets.ts";
import type { Change, Features } from "../../../core/control.ts";
import type { Memory } from "./zones.ts";
import { element } from "../../../core/dom.ts";
import { clamp } from "../../../core/math.ts";
import { white } from "../../../components/light/white.ts";
import { explain, t } from "../../../core/i18n.ts";

export type Look = Pick<Preset, "color" | "kelvin" | "cells">;

export interface PresetLight {
  sku: string;
  features: Features;
  /** In percent. */
  range: [number, number] | null;
  kept: Memory | null;
  /** `true`: `kept` holds LEDs, else segments. */
  leds: boolean;
  /** `null` for a strip. */
  columns: number | null;
}

/** A color or a white fits every model that can play it. Cells fit only their model. */
export function fits(preset: Preset, light: PresetLight): boolean {
  if (preset.cells !== undefined) return preset.sku === light.sku;
  if (preset.color !== undefined) return light.features.color;
  const bounds = light.features.colorTemp;
  const kelvin = preset.kelvin ?? 0;
  return bounds !== null && kelvin >= bounds[0] && kelvin <= bounds[1];
}

/** Clamps the brightness to the light. `null` when the light has another number of cells than the preset. */
function presetChange(preset: Preset, light: PresetLight): Change | null {
  const { range, kept } = light;
  const level = preset.brightness;
  const dim = level === undefined || range === null ? {} : { brightness: clamp(level, range) };
  if (preset.color !== undefined) return { color: preset.color, ...dim };
  if (preset.kelvin !== undefined) return { kelvin: preset.kelvin, ...dim };
  const cells = preset.cells ?? [];
  if (kept === null || cells.length !== kept.colors.length) return null;
  if (light.leds) return { draw: cells, ...dim };
  return { segment: { colors: cells }, gradient: kept.gradient, ...dim };
}

/** `failed` also gets a preset that the light cannot apply. */
export function playPreset(
  preset: Preset,
  light: PresetLight,
  run: (change: Change) => Promise<void>,
  failed: (message: string) => void,
): void {
  const change = presetChange(preset, light);
  if (change === null) {
    failed(t("panel.preset.size"));
    return;
  }
  run(change).catch((failure: unknown) => {
    failed(explain(failure));
  });
}

export function snapshot(preset: Preset, columns: number | null): HTMLElement {
  const box = element("span", "panel-snap");
  if (preset.cells === undefined) {
    box.style.background = preset.color ?? white(preset.kelvin ?? 6500);
    return box;
  }
  box.classList.add("cells");
  // A strip folds into a square.
  box.style.setProperty("--columns", String(columns ?? Math.ceil(Math.sqrt(preset.cells.length))));
  box.append(
    ...preset.cells.map((hex) => {
      const cell = element("span", "");
      cell.style.background = hex;
      return cell;
    }),
  );
  return box;
}
