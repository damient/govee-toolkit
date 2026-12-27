import { type Preset, addPreset, deletePreset, updatePreset } from "../../../core/presets.ts";
import { type Look, type PresetLight, playPreset } from "../../../components/look/presets.ts";
import { type PresetButton, presetButton } from "./preset-button.ts";
import { confirmDelete, defaultName } from "./preset-form.ts";
import type { Change } from "../../../core/control.ts";
import { type ColorPart, type White, WHITE } from "../../../components/look/color.ts";
import type { Slider } from "../../../components/look/fields.ts";
import type { Tab, Tabs } from "../../../components/look/tabs.ts";
import { presetsTab } from "./preset-list.ts";


/** The panel fills these parts as it builds them. An edit sets them to the values of a preset. */
export interface PresetView {
  color: ColorPart | null;
  white: White | null;
  levels: Slider[];
  tabs: Tabs | null;
}

/** An edit applies the preset, opens its tab with its values, and makes the buttons save into the preset. */
export class PresetsUi {
  readonly view: PresetView = { color: null, white: null, levels: [], tabs: null };
  private readonly light: PresetLight;
  private readonly run: (change: Change) => Promise<void>;
  private readonly fail: (failure: unknown) => void;
  private readonly brightness: () => number | null;
  private editing: Preset | null = null;
  private head: PresetButton | null = null;

  /** `brightness` answers in percent. */
  constructor(
    light: PresetLight,
    run: (change: Change) => Promise<void>,
    fail: (failure: unknown) => void,
    brightness: () => number | null,
  ) {
    this.light = light;
    this.run = run;
    this.fail = fail;
    this.brightness = brightness;
  }

  tab(shown: (on: boolean) => void): Tab {
    return presetsTab(
      this.light,
      {
        apply: (preset) => {
          playPreset(preset, this.light, this.run, this.fail);
        },
        edit: (preset) => {
          this.edit(preset);
        },
        remove: (preset) => {
          this.remove(preset);
        },
      },
      shown,
    );
  }

  /** `null` with no look. It saves the drawing from the Draw tab, the color from the other tabs, and the brightness. */
  button(looks: { color?: () => Look; draw?: () => Look }, tab: () => string | undefined): HTMLElement | null {
    const { color, draw } = looks;
    const fallback = color ?? draw;
    if (fallback === undefined) return null;
    const look = (): Look => (tab() === "draw" && draw ? draw() : fallback());
    this.head = presetButton({
      start: () => ({ name: this.editing?.name ?? defaultName(), editing: this.editing !== null }),
      save: (name) => {
        this.save(look(), name);
      },
      cancel: () => {
        this.editing = null;
      },
    });
    return this.head.node;
  }

  private save(look: Look, name: string): void {
    const editing = this.editing;
    const level = this.brightness();
    const dim = level === null ? {} : { brightness: Math.round(level) };
    // A drawing belongs to the model that shows it.
    const sku = look.cells === undefined ? (editing?.sku ?? this.light.sku) : this.light.sku;
    const preset = { name, sku, ...look, ...dim };
    this.editing = null;
    (editing === null ? addPreset(preset) : updatePreset(editing.id, preset)).catch((failure: unknown) => {
      this.fail(failure);
    });
  }

  private edit(preset: Preset): void {
    playPreset(preset, this.light, this.run, this.fail);
    const { color, white, levels, tabs } = this.view;
    tabs?.select(preset.cells === undefined ? "color" : "draw");
    if (preset.color !== undefined) color?.show(preset.color);
    if (preset.kelvin !== undefined) {
      white?.set(preset.kelvin);
      color?.show(WHITE);
    }
    const { brightness } = preset;
    if (brightness !== undefined) for (const level of levels) level.set(brightness);
    this.editing = preset;
    this.head?.open(preset.name, true);
  }

  private remove(preset: Preset): void {
    confirmDelete(preset.name)
      .then(async (yes) => {
        if (!yes) return;
        await deletePreset(preset.id);
        if (this.editing?.id === preset.id) this.editing = null;
      })
      .catch((failure: unknown) => {
        this.fail(failure);
      });
  }
}
