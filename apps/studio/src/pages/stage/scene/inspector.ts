// The inspector of the selected layer: its place in time, its blend, and the
// parameters that the manifest of its effect declares.

import { type Choices, control, number, select } from "./params.ts";
import { type Editor, fades, span } from "./edit.ts";
import type { Layer } from "../../../core/stage.ts";
import { TRASH } from "../../../components/icon/icon.ts";
import { alert } from "../../../components/alert/alert.ts";
import { cueInspector } from "./cue-inspector.ts";
import { element } from "../../../core/dom.ts";
import { iconButton } from "../../setup/room.ts";
import { remove } from "./clips.ts";
import { round } from "./fit.ts";
import { t } from "../../../core/i18n.ts";

const BLENDS = ["screen", "add", "max", "over"];

function field(name: string, input: HTMLElement): HTMLElement {
  const box = element("label", "stage-field wide");
  box.append(element("span", "stage-field-name", name), input);
  return box;
}


function row(...nodes: HTMLElement[]): HTMLElement {
  const box = element("div", "stage-pair");
  box.append(...nodes);
  return box;
}

function timing(layer: Layer, editor: Editor, edit: () => void): HTMLElement[] {
  const [from, to] = span(layer, editor.duration);
  const [fadeIn, fadeOut] = fades(layer);
  const seconds = { min: 0, max: editor.duration, step: 0.01 };
  return [
    row(
      field(t("stage.layer.from"), number(from, (v) => { layer.from = round(v); edit(); }, seconds)),
      field(t("stage.layer.to"), number(to, (v) => { layer.to = round(v); edit(); }, seconds)),
    ),
    row(
      field(t("stage.layer.fade.in"), number(fadeIn, (v) => { layer.fade = [Math.max(0, v), fades(layer)[1]]; edit(); }, { min: 0, step: 0.05 })),
      field(t("stage.layer.fade.out"), number(fadeOut, (v) => { layer.fade = [fades(layer)[0], Math.max(0, v)]; edit(); }, { min: 0, step: 0.05 })),
    ),
    row(
      field(t("stage.layer.opacity"), number(layer.opacity ?? 1, (v) => { layer.opacity = Math.max(0, Math.min(1, v)); edit(); }, { min: 0, max: 1, step: 0.05 })),
      field(t("stage.layer.blend"), select(BLENDS.map((b) => [b, b]), layer.blend ?? "screen", (v) => { layer.blend = v; edit(); })),
    ),
  ];
}

function params(layer: Layer, editor: Editor, choices: Choices, edit: () => void): HTMLElement[] {
  if (layer.effect === "") return editor.effects().length > 0 ? [] : [alert({ tone: "info", title: t("stage.effect.none") })];
  const effect = editor.effect(layer.effect);
  if (!effect) return [alert({ tone: "warning", title: t("stage.effect.missing") })];
  if (effect.params.length === 0) return [];
  const box = element("div", "stage-params");
  box.append(element("h3", "stage-sub", t("stage.layer.params")));
  for (const param of effect.params) {
    // `null` in the layer is the unset value of an optional parameter, not a missing value.
    const value = layer.params && param.key in layer.params ? layer.params[param.key] : param.default;
    box.append(
      field(
        param.key,
        control(param, value, (next) => {
          layer.params = { ...layer.params, [param.key]: next };
          edit();
        }, choices),
      ),
    );
  }
  return [box];
}

/** The seconds that a scene with no track accepts, as the server checks them. */
export const DURATION = { min: 1, max: 86_400 };

/** The duration of a scene with no track. The player takes it after a save. */
function durationField(editor: Editor): HTMLElement {
  const input = element("input", "stage-input");
  input.type = "number";
  Object.assign(input, { min: String(DURATION.min), max: String(DURATION.max), step: "1", value: String(editor.duration) });
  input.addEventListener("change", () => {
    const v = Number(input.value);
    if (input.value === "" || !Number.isFinite(v) || v < DURATION.min || v > DURATION.max) {
      input.value = String(editor.duration);
      return;
    }
    editor.data.duration = v;
    input.blur();
    editor.changed("duration");
  });
  return field(t("stage.scene.duration"), input);
}

/** Draw the inspector of the selected layer or cue. A field that holds the focus keeps the inspector as it is. */
export function inspector(side: HTMLElement, editor: Editor, choices: Choices): void {
  const focus = document.activeElement;
  if (focus instanceof HTMLElement && side.contains(focus) && focus.matches("input, textarea, select")) return;
  const cue = editor.cues ? editor.cue() : undefined;
  if (cue) {
    cueInspector(side, editor, cue);
    return;
  }
  const layer = editor.layer();
  if (!layer) {
    const quiet = element("p", "stage-quiet", t(editor.cues ? "stage.cue.none" : "stage.layer.none"));
    side.replaceChildren(...(editor.track === null ? [durationField(editor)] : []), quiet);
    return;
  }
  const edit = (): void => {
    editor.changed("layers");
  };
  const head = element("div", "stage-inspector-head");
  const name = layer.effect === "" ? t("stage.effect.empty") : (editor.effect(layer.effect)?.name ?? layer.effect);
  const title = element("h2", "stage-section-title", name);
  const trash = iconButton(TRASH, t("stage.layer.delete"));
  trash.classList.add("stage-danger");
  trash.addEventListener("click", () => {
    remove(editor);
  });
  head.append(title, trash);
  const effects: [string, string][] = layer.effect === "" ? [["", t("stage.effect.pick")], ...editor.effects()] : editor.effects();
  const rows = editor.rows().map((item): [string, string] => [item.id, item.label]);
  side.replaceChildren(
    head,
    field(t("stage.layer.effect"), select(effects, layer.effect, (v) => {
      layer.effect = v;
      edit();
      // The parameters change with the effect: draw them again.
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
      editor.emit("select");
    })),
    field(t("stage.layer.row"), select(rows, layer.row, (v) => { layer.row = v; edit(); })),
    ...timing(layer, editor, edit),
    ...params(layer, editor, choices, edit),
  );
}
