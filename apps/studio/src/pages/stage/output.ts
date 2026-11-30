// The Lights switch of the player: off keeps the preview and sends nothing to the lights.

import { type PlayerState, output } from "../../core/stage.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";

let lights = true;

export const lightsOn = (): boolean => lights;

/** Take the switch of a player state. */
export function follow(state: PlayerState): void {
  lights = state.lights;
}

export function toggleLights(): void {
  const on = !lights;
  lights = on;
  output(on, true).catch((error: unknown) => {
    lights = !on;
    faultToast(error, t("stage.output.failed"));
  });
}
