import type { Change, Status } from "./control.ts";

/**
 * The one thing that a light shows. A new one replaces the last: each control of the panel marks itself from it, so
 * that one control at a time stays pressed.
 */
export type Shown =
  | { kind: "color"; hex: string }
  | { kind: "white"; kelvin: number }
  /** A drawing or a paint of zones. */
  | { kind: "draw" }
  /** `hue`: the color choice of the scene, 0 for its own colors. */
  | { kind: "scene"; code: string; hue: number }
  | { kind: "music"; code: number };

/** A control that marks itself from what the light shows. `null`: the panel does not know. */
export interface Marks {
  show(shown: Shown | null): void;
}

/**
 * What the light shows after `change`, or `undefined` for a change that keeps it (power, brightness, gradient). The
 * order is the one of the server: a drawing goes last, so it wins.
 */
export function shownAfter(change: Change): Shown | undefined {
  if (change.draw !== undefined || change.segment !== undefined) return { kind: "draw" };
  if (change.scene !== undefined) return { kind: "scene", code: change.scene, hue: change.hue ?? 0 };
  if (change.music !== undefined) return { kind: "music", code: change.music.effect };
  if (change.kelvin !== undefined) return { kind: "white", kelvin: change.kelvin };
  if (change.color !== undefined) return { kind: "color", hex: change.color };
  return undefined;
}

/** What the light shows when the panel opens. `drawn`: the light shows a drawing. */
export function shownOf(state: Status, drawn: boolean): Shown | null {
  if (drawn) return { kind: "draw" };
  if (state.scene !== null) return { kind: "scene", code: state.scene, hue: state.hue ?? 0 };
  if (state.music !== null) return { kind: "music", code: state.music };
  if (state.kelvin !== null && state.kelvin > 0) return { kind: "white", kelvin: state.kelvin };
  if (state.color !== null) return { kind: "color", hex: state.color };
  return null;
}

/** The fields of `Status` that follow `shown`: the scene and the music effect are `null` unless the light shows them. */
export function lookFields(shown: Shown): Pick<Status, "scene" | "hue" | "music"> {
  return {
    scene: shown.kind === "scene" ? shown.code : null,
    hue: shown.kind === "scene" ? shown.hue : null,
    music: shown.kind === "music" ? shown.code : null,
  };
}

/** The tab of the panel that holds the control of `shown`. */
export function tabOf(shown: Shown | null): string {
  const tabs: Record<Shown["kind"], string> = { color: "color", white: "color", draw: "draw", scene: "scenes", music: "music" };
  return shown === null ? "color" : tabs[shown.kind];
}
