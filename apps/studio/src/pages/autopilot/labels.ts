// The text of a scene, a schedule and a time of Autopilot.

import { type Day, type Program, type ProgramScene, type Schedule, DAYS } from "../../core/autopilot.ts";
import { language, t } from "../../core/i18n.ts";
import type { Targets } from "../remote/targets.ts";

/** The value of an option: the kind, the track and the scene. */
export const keyOf = (scene: ProgramScene): string => JSON.stringify([scene.kind, scene.kind === "stage" ? (scene.track ?? null) : null, scene.scene]);

export interface Choice {
  key: string;
  name: string;
  scene: ProgramScene;
}

const choice = (name: string, scene: ProgramScene): Choice => ({ key: keyOf(scene), name, scene });

/** The basic scenes, then the Stage scenes, as `keyOf` gives them. */
export function choices(known: Targets): Choice[] {
  return [
    ...known.basic.map((item) => choice(item.name, { kind: "basic", scene: item.id })),
    ...known.stage.map((item) =>
      choice(`${t("autopilot.stage")}: ${item.name}`, item.track === null ? { kind: "stage", scene: item.id } : { kind: "stage", track: item.track, scene: item.id }),
    ),
  ];
}

export function sceneName(scene: ProgramScene | null, program: Program, known: Targets): string {
  const target = scene ?? { kind: "basic", scene: program.base };
  return choices(known).find((item) => item.key === keyOf(target))?.name ?? t("autopilot.missing");
}

/** Monday 2024-01-01 starts the week of the names. */
export function dayName(day: Day): string {
  const date = new Date(2024, 0, 1 + DAYS.indexOf(day));
  return new Intl.DateTimeFormat(language(), { weekday: "short" }).format(date);
}

export function scheduleLine(schedule: Schedule): string {
  const days = schedule.days.length === DAYS.length ? t("autopilot.everyday") : schedule.days.map((day) => dayName(day)).join(", ");
  if (schedule.end === undefined) return t("autopilot.schedule.open", { days, start: schedule.start });
  return t("autopilot.schedule.line", { days, start: schedule.start, end: schedule.end });
}

/** `HH:MM` in local time, of a time in seconds since 1970. */
export function clockOf(seconds: number): string {
  return new Date(seconds * 1000).toLocaleTimeString(language(), { hour: "2-digit", minute: "2-digit" });
}

/** `H:MM` of a time in seconds, and back. */
export function hoursOf(seconds: number): string {
  const minutes = Math.round(seconds / 60);
  return `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
}

export function secondsOf(text: string): number | null {
  const match = /^(\d{1,3}):([0-5]\d)$/u.exec(text);
  if (match === null) return null;
  return (Number(match[1]) * 60 + Number(match[2])) * 60;
}
