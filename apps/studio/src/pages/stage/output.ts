// The Lights switch of the player: off keeps the preview and sends nothing to the lights.

import { BULB, BULB_OFF, icon } from "../../components/icon/icon.ts";
import { type Player, type Target, targetOf } from "../../core/library.ts";
import { output } from "../../core/stage.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { iconButton } from "../../components/button/button.ts";
import { t } from "../../core/i18n.ts";

let lights = true;
/** The player of the last state: the switch acts on it. */
let target: Target;
const shown = new Set<() => void>();

const changed = (): void => {
  for (const show of shown) show();
};

export function follow(state: Player): void {
  target = targetOf(state);
  if (state.lights === lights) return;
  lights = state.lights;
  changed();
}

function toggleLights(): void {
  const on = !lights;
  lights = on;
  changed();
  output(on, true, target).catch((error: unknown) => {
    lights = !on;
    changed();
    faultToast(error, t("stage.output.failed"));
  });
}

export function lightsButton(signal: AbortSignal): HTMLButtonElement {
  const button = iconButton(BULB, t("stage.output.lights"));
  const show = (): void => {
    button.setAttribute("aria-pressed", String(lights));
    button.replaceChildren(icon(lights ? BULB : BULB_OFF));
  };
  button.addEventListener("click", toggleLights);
  shown.add(show);
  signal.addEventListener("abort", () => {
    shown.delete(show);
  });
  show();
  return button;
}
