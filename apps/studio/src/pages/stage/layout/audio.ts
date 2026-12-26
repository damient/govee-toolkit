import { type Outputs, audioOutputs } from "../../../core/audio.ts";
import { changed, checkpoint, state } from "../../../components/room-view/model.ts";
import { element } from "../../../core/dom.ts";
import { help } from "../../../components/help/help.ts";
import { t } from "../../../core/i18n.ts";

let found: Outputs = { outputs: [], default: null };

/** Once per open of the editor. A failure keeps the list empty. */
export function loadOutputs(ready: () => void): void {
  audioOutputs()
    .then((outputs) => {
      found = outputs;
      ready();
    })
    .catch(() => {
      found = { outputs: [], default: null };
    });
}

function option(value: string, text: string): HTMLOptionElement {
  const node = element("option", "", text);
  node.value = value;
  return node;
}

/** The first option is the default output, which the rooms with no output share. The Save button writes the change. */
export function soundSection(): HTMLElement | null {
  if (found.outputs.length === 0 && state.audio === undefined) return null;
  const select = element("select", "stage-input");
  const fallback = found.outputs.find((item) => item.id === found.default);
  const first = fallback === undefined ? t("stage.room.audio.default") : `${t("stage.room.audio.default")} (${fallback.name})`;
  select.append(option("", first));
  // The default output keeps the first option: a room that names it would open a second player on it.
  for (const item of found.outputs) if (item.id !== found.default || item.id === state.audio) select.append(option(item.id, item.name));
  // An output that the computer does not list now stays the choice of the room.
  if (state.audio !== undefined && !found.outputs.some((item) => item.id === state.audio)) select.append(option(state.audio, state.audio));
  select.value = state.audio ?? "";
  select.addEventListener("change", () => {
    checkpoint();
    state.audio = select.value === "" ? undefined : select.value;
    changed({ panel: false });
  });
  const head = element("h2", "stage-section-title", t("stage.sound"));
  head.append(help(t("stage.room.audio.help")));
  select.setAttribute("aria-label", t("stage.sound"));
  const box = element("div", "stage-field wide");
  box.append(select);
  const section = element("section", "stage-section");
  section.append(head, box);
  return section;
}
