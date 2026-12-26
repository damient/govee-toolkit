import "./rejoin.css";
import { wifi } from "../../core/ble.ts";
import { go, pathOf } from "../../core/router.ts";
import { type Flow, stepHead } from "../../components/steps/steps.ts";
import { lightsStep } from "./lights.ts";
import { networkStep } from "./network.ts";

const FLOW: Flow = {
  title: "rejoin.title",
  label: "rejoin.steps",
  steps: [
    { key: "rejoin.step.network", page: "wifi" },
    { key: "rejoin.step.lights", page: "wifi/lights" },
  ],
};

export function rejoinNetwork(view: HTMLElement): void {
  stepHead(view, FLOW, 0, pathOf("settings"));
  view.append(networkStep());
}

/** With no saved network, the first step shows instead. */
export function rejoinLights(view: HTMLElement, signal: AbortSignal): void {
  stepHead(view, FLOW, 1, pathOf("wifi"));
  view.append(lightsStep(signal));
  wifi().then(
    (state) => {
      if (!state.saved && !signal.aborted) go(pathOf("wifi"), true);
    },
    () => {},
  );
}
