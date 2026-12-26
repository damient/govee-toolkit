import type { Program } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import type { Power } from "./power.ts";

/** An empty ID is the one program of Studio, or none when there are more. */
export function findProgram(studio: Studio, id: string): Program | undefined {
  if (id !== "") return studio.programs.find((program) => program.id === id);
  return studio.programs.length === 1 ? studio.programs[0] : undefined;
}

/** Whether the program runs, or any of them for a key with no program. */
export function isActive(studio: Studio, id: string): boolean {
  const program = findProgram(studio, id);
  return program === undefined ? id === "" && studio.programs.some((item) => item.running) : program.running;
}

/** `off` with no program stops every program. */
export async function autopilot(studio: Studio, id: string, wanted: Power): Promise<void> {
  await studio.readPrograms();
  const on = wanted === "toggle" ? !isActive(studio, id) : wanted === "on";
  if (on === isActive(studio, id)) return;
  const program = findProgram(studio, id);
  if (program === undefined && (on || id !== "")) throw new Error(id === "" ? "the key has no program" : "the program is gone");
  await studio.request("POST", `/autopilot/${on ? "start" : "stop"}`, program === undefined ? {} : { program: program.id });
  await studio.readPrograms();
}
