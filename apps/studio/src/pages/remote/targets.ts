// The scenes and the tracks that an action can name, and the label of an action.

import { type Key, t } from "../../core/i18n.ts";
import { loadBasicScenes } from "../../core/basic-scenes.ts";
import { sharedLibrary } from "../../core/library.ts";
import { type Room, rooms } from "../../core/api.ts";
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
  /** The rooms that an action can name. */
  rooms: Target[];
}

/** No target: the value before the first read. */
export const none: Targets = { basic: [], stage: [], tracks: [], rooms: [] };

/** A list that does not load stays empty: the page still shows the actions. Give `list` when the page reads the rooms too. */
export async function targets(list: Promise<Room[]> = rooms()): Promise<Targets> {
  const [scenes, names, places] = await Promise.all([loadBasicScenes().catch(() => []), sharedLibrary().catch(() => null), list.catch(() => [])]);
  const basic = scenes.map((scene) => ({ track: null, id: scene.id, name: scene.name, timed: scene.track !== undefined }));
  const roomList = places.map((room) => ({ track: null, id: room.id, name: room.name }));
  if (names === null) return { ...none, basic, rooms: roomList };
  return {
    basic,
    rooms: roomList,
    stage: [
      ...names.tracks.flatMap((track) => track.scenes.map((scene) => ({ track: track.id, id: scene.id, name: t("remote.named", { kind: track.title, name: scene.name }) }))),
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
  const titled = (name: string): string => t("remote.named", { kind, name });
  if (run.kind === "basic_scene") return titled(named(known.basic, (item) => item.id === run.scene));
  if (run.kind === "stage_scene") return titled(named(known.stage, (item) => item.id === run.scene && item.track === (run.track ?? null)));
  if (run.kind === "track") return titled(named(known.tracks, (item) => item.id === run.track));
  return run.kind === "brightness" ? titled(`${String(run.level)} %`) : kind;
}

/** `false` for an action that ends when the lights answer. */
export function isTimed(run: Run, known: Targets): boolean {
  if (run.kind === "basic_scene") return known.basic.find((item) => item.id === run.scene)?.timed ?? false;
  return run.kind === "stage_scene" || run.kind === "track";
}
