import "./setup.css";
import { findStep } from "./find.ts";
import { roomsStep } from "./rooms.ts";
import { protectStep } from "./protect.ts";
import { pathOf } from "../../core/router.ts";
import { type Flow, stepHead } from "../../components/steps/steps.ts";

const FLOW: Flow = {
  title: "setup.title",
  label: "setup.steps",
  steps: [
    { key: "setup.step.find", page: "setup" },
    { key: "setup.step.rooms", page: "setup/rooms" },
    { key: "setup.step.access", page: "setup/access" },
  ],
};

export function setup(view: HTMLElement): void {
  stepHead(view, FLOW, 0, pathOf("home"));
  view.append(findStep());
}

export function rooms(view: HTMLElement, signal: AbortSignal): void {
  stepHead(view, FLOW, 1, pathOf("setup"));
  view.append(roomsStep(signal));
}

export function protect(view: HTMLElement): void {
  stepHead(view, FLOW, 2, pathOf("setup/rooms"));
  view.append(protectStep());
}
