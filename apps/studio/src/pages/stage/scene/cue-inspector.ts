// The inspector of the selected cue: its label, its light, its time, and the
// controls of Home for its values.

import { cueText, nameLight } from "./cue-look.ts";
import { bounds, removeCue } from "./cue-ops.ts";
import { cueValues } from "./cue-values.ts";
import { number } from "./params.ts";
import type { Cue } from "../../../core/stage.ts";
import type { Editor } from "./edit.ts";
import { TRASH } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { faultToast } from "../../../components/toast/toast.ts";
import { help } from "../../../components/help/help.ts";
import { iconButton } from "../../setup/room.ts";
import { loading } from "../../../components/loading/loading.ts";
import { round } from "./fit.ts";
import { t } from "../../../core/i18n.ts";

/** An edit of the inspector draws nothing again: its controls already show it. */
let own = false;
let drawn: string | null = null;

function field(name: string, input: HTMLElement): HTMLElement {
  const box = element("label", "stage-field wide");
  box.append(element("span", "stage-field-name", name), input);
  return box;
}

function labelInput(cue: Cue, edit: () => void): HTMLInputElement {
  const input = element("input", "stage-input");
  input.type = "text";
  input.value = cue.label ?? "";
  input.placeholder = cueText({ ...cue, label: "" }, nameLight(cue, []));
  input.addEventListener("change", () => {
    const text = input.value.trim();
    if (text === "") delete cue.label;
    else cue.label = text;
    edit();
  });
  return input;
}

/** The light of the row. A light that did not answer gets a hint: its controls wait for its status. */
function lightField(cue: Cue, editor: Editor): HTMLElement {
  const box = element("div", "stage-field wide");
  const name = editor.rows().find((row) => row.id === cue.row)?.label ?? cue.row;
  const value = element("span", "stage-light-name", name);
  if ((editor.lights?.silent([cue.row]) ?? []).length > 0) value.append(help(t("stage.cue.silent")));
  box.append(element("span", "stage-field-name", t("stage.cue.light")), value);
  return box;
}

function values(cue: Cue, editor: Editor, edit: () => void): HTMLElement[] {
  const set = editor.lights;
  const ids = set?.of(cue) ?? [];
  if (set === null || !set.ready(ids)) return [loading({ block: true })];
  return cueValues({
    set: cue.set,
    common: set.common(ids),
    edit: (next) => {
      if (Object.keys(next).length === 0) return false;
      cue.set = next;
      edit();
      return true;
    },
    fail: (failure) => {
      faultToast(failure);
    },
  });
}

/** Draw the inspector of the selected cue. A field that holds the focus, or an edit of the inspector, keeps it as it is. */
export function cueInspector(side: HTMLElement, editor: Editor, cue: Cue): void {
  if (own && drawn === cue.id) return;
  drawn = cue.id;
  const light = nameLight(cue, editor.lights?.ids() ?? []);
  const title = element("h2", "stage-section-title", cueText(cue, light));
  const edit = (): void => {
    own = true;
    try {
      editor.changed("cues");
    } finally {
      own = false;
    }
    title.textContent = cueText(cue, light);
  };
  const head = element("div", "stage-inspector-head");
  const trash = iconButton(TRASH, t("stage.cue.delete"));
  trash.classList.add("stage-danger");
  trash.addEventListener("click", () => {
    removeCue(editor);
  });
  head.append(title, trash);
  const [low, high] = bounds(editor, cue);
  const seconds = { min: low, max: high, step: 0.01 };
  side.replaceChildren(
    head,
    field(t("stage.cue.label"), labelInput(cue, edit)),
    lightField(cue, editor),
    field(t("stage.cue.at"), number(cue.at, (v) => { cue.at = round(Math.max(low, Math.min(high, v))); edit(); }, seconds)),
    ...values(cue, editor, edit),
  );
}
