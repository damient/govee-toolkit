import { type Mode, readDreamview } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import type { Power } from "./power.ts";

/** With no `mode`, a run in any mode counts. */
export function isRunning(studio: Studio, mode: Mode | null): boolean {
  const { state, mode: current } = studio.dreamview;
  return (state === "on" || state === "starting") && (mode === null || mode === current);
}

/** A toggle in the other mode changes the mode. `off` stops a run in any mode. */
export async function dreamview(studio: Studio, mode: Mode, wanted: Power): Promise<void> {
  // As in Studio: a start goes to its end.
  if (studio.dreamview.state === "starting") return;
  const on = wanted === "toggle" ? !isRunning(studio, mode) : wanted === "on";
  if (on ? isRunning(studio, mode) : !isRunning(studio, null)) return;
  if (on) studio.setDreamview({ state: "starting", mode, fault: null });
  try {
    const answer = on ? await studio.request("POST", "/dreamview/start", { mode }) : await studio.request("POST", "/dreamview/stop", {});
    studio.setDreamview(readDreamview(answer));
  } catch (error) {
    studio.setDreamview({ state: "off", mode, fault: null });
    throw error;
  }
  if (studio.dreamview.state === "failed") throw new Error(`DreamView did not start: ${studio.dreamview.fault ?? "no reason"}`);
}
