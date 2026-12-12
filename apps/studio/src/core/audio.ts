// `/api/audio/outputs`: the audio outputs of the computer that runs the server.

import { Failure, request } from "./http.ts";

export interface Output {
  id: string;
  name: string;
}

export interface Outputs {
  outputs: Output[];
  /** The ID of the default output, or `null` when the computer has none. */
  default: string | null;
}

const isOutput = (value: unknown): value is Output =>
  typeof value === "object" && value !== null && "id" in value && typeof value.id === "string" && "name" in value && typeof value.name === "string";

export async function audioOutputs(): Promise<Outputs> {
  const body = await request("/api/audio/outputs");
  if (typeof body !== "object" || body === null || !("outputs" in body) || !Array.isArray(body.outputs)) throw new Failure("unreadable");
  const list: unknown[] = body.outputs;
  const fallback = "default" in body && typeof body.default === "string" ? body.default : null;
  return { outputs: list.filter((item) => isOutput(item)), default: fallback };
}
