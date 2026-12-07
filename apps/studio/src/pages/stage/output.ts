// The Lights switch of the player: off keeps the preview and sends nothing to the lights.

import { BULB, BULB_OFF, icon } from "../../components/icon/icon.ts";
import type { Player } from "../../core/library.ts";
import { output } from "../../core/stage.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { iconButton } from "../../components/button/button.ts";
import { t } from "../../core/i18n.ts";

let lights = true;
const shown = new Set<() => void>();

const changed = (): void => {
  for (const show of shown) show();
};

/** Take the switch of a player state. */
export function follow(state: Player): void {
  if (state.lights === lights) return;
  lights = state.lights;
  changed();
}

function toggleLights(): void {
  const on = !lights;
  lights = on;
  changed();
  output(on, true).catch((error: unknown) => {
    lights = !on;
    changed();
    faultToast(error, t("stage.output.failed"));
  });
}

/** The switch as a button: a lit bulb when the player sends to the lights. */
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
