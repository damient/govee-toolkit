import { type Look, lookAll, lookStatus, takesLook } from "../../core/look-all.ts";
import { PALETTE, icon } from "../../components/icon/icon.ts";
import type { Light } from "./panel.ts";
import { element } from "../../core/dom.ts";
import { labelOf } from "../../core/api.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { latest } from "../../core/latest.ts";
import { lightFault } from "../../components/fault/fault.ts";
import { lookPicker } from "../home/panel/look-picker.ts";
import { t } from "../../core/i18n.ts";

export interface PanelColor {
  button: HTMLButtonElement;
  /** Under the controls. A bubble would go out of the window. */
  box: HTMLElement;
  /** After each answer of a light. */
  draw(): void;
  close(): void;
}

const paint = (lights: Light[], look: Look): Promise<void> =>
  lookAll(lights, look, {
    id: (light) => light.found.id,
    state: (light) => light.state,
    took: (light, taken) => {
      if (light.state !== null) light.state = { ...light.state, ...lookStatus(taken), on: true };
    },
    gone: (light) => {
      light.state = null;
    },
    failed: (light, message) => {
      faultToast(lightFault(message), labelOf(light.found));
    },
  });

/** One color or one white for every light that answers. */
export function panelColor(lights: () => Light[], fail: (failure: unknown) => void): PanelColor {
  const button = element("button", "icon-button panel-palette");
  button.type = "button";
  button.setAttribute("aria-label", t("panel.tab.color"));
  button.append(icon(PALETTE));
  const box = element("div", "panel-colors");
  const send = latest((look: Look) => paint(lights(), look), fail);
  const close = (): void => {
    box.hidden = true;
    box.replaceChildren();
    button.setAttribute("aria-expanded", "false");
  };
  button.addEventListener("click", () => {
    if (box.hidden !== true) {
      close();
      return;
    }
    const lit = lights().flatMap(({ state }) => (state === null ? [] : [{ state, drawn: state.drawing !== null }]));
    const picker = lookPicker(lit, send, fail);
    if (picker === null) return;
    box.replaceChildren(picker);
    box.hidden = false;
    button.setAttribute("aria-expanded", "true");
  });
  close();
  return {
    button,
    box,
    draw() {
      button.disabled = !lights().some((light) => takesLook(light.state));
    },
    close,
  };
}
