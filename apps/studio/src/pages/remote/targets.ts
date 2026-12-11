// The scenes and the tracks that an action can name, and the label of an action.

import { type Key, t } from "../../core/i18n.ts";
import { loadBasicScenes } from "../../core/basic-scenes.ts";
import { library } from "../../core/library.ts";
import { rooms } from "../../core/api.ts";
import type { Run } from "../../core/remote.ts";

export interface Target {
  /** `null` for a Stage scene with no track. */
  track: string | null;
  id: string;
  name: string;
}

export interface Targets {
  /** A basic scene with a track plays for a time. */
  basic: (Target & { timed: boolean })[];
  stage: Target[];
  tracks: Target[];
  /** The rooms that a power or a brightness can name. */
  rooms: Target[];
}

const none: Targets = { basic: [], stage: [], tracks: [], rooms: [] };

/** A list that does not load stays empty: the page still shows the actions. */
export async function targets(): Promise<Targets> {
  const [scenes, names, places] = await Promise.all([loadBasicScenes().catch(() => []), library().catch(() => null), rooms().catch(() => [])]);
  const basic = scenes.map((scene) => ({ track: null, id: scene.id, name: scene.name, timed: scene.track !== undefined }));
  const roomList = places.map((room) => ({ track: null, id: room.id, name: room.name }));
  if (names === null) return { ...none, basic, rooms: roomList };
  return {
    basic,
    rooms: roomList,
    stage: [
      ...names.tracks.flatMap((track) => track.scenes.map((scene) => ({ track: track.id, id: scene.id, name: `${track.title}: ${scene.name}` }))),
      ...names.scenes.map((scene) => ({ track: null, id: scene.id, name: scene.name })),
    ],
    tracks: names.tracks.map((track) => ({ track: track.id, id: track.id, name: track.title })),
  };
}

export type Choice = "basic_scene" | "stage_scene" | "track" | "stop" | "pause" | "on" | "off" | "brightness";

export const CHOICES: readonly Choice[] = ["basic_scene", "stage_scene", "track", "stop", "pause", "on", "off", "brightness"];

export const KINDS: Record<Choice, Key> = {
  basic_scene: "remote.kind.basic_scene",
  stage_scene: "remote.kind.stage_scene",
  track: "remote.kind.track",
  stop: "remote.kind.stop",
  pause: "remote.kind.pause",
  on: "remote.kind.on",
  off: "remote.kind.off",
  brightness: "remote.kind.brightness",
};

export function choiceOf(run: Run): Choice {
  if (run.kind === "power") return run.on ? "on" : "off";
  return run.kind;
}

const named = (list: Target[], match: (item: Target) => boolean): string => list.find((item) => match(item))?.name ?? t("remote.missing");

/** The kind, then the name of the scene or the track, or the level. */
export function labelOf(run: Run, known: Targets): string {
  const kind = t(KINDS[choiceOf(run)]);
  if (run.kind === "basic_scene") return `${kind}: ${named(known.basic, (item) => item.id === run.scene)}`;
  if (run.kind === "stage_scene") return `${kind}: ${named(known.stage, (item) => item.id === run.scene && item.track === (run.track ?? null))}`;
  if (run.kind === "track") return `${kind}: ${named(known.tracks, (item) => item.id === run.track)}`;
  const label = run.kind === "brightness" ? `${kind}: ${String(run.level)} %` : kind;
  if ((run.kind !== "power" && run.kind !== "brightness") || run.room === undefined) return label;
  return `${label} · ${named(known.rooms, (item) => item.id === run.room)}`;
}

/** `false` for an action that ends when the lights answer. */
export function isTimed(run: Run, known: Targets): boolean {
  if (run.kind === "basic_scene") return known.basic.find((item) => item.id === run.scene)?.timed ?? false;
  return run.kind === "stage_scene" || run.kind === "track";
}
