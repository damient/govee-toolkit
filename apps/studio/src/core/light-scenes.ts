import { Failure, request } from "./http.ts";
import { devicePath } from "./api.ts";

/** A scene of the library of the model, that the light plays. */
export interface LightScene {
  name: string;
  category: string;
  code: number;
}

function asScene(value: unknown): LightScene | null {
  if (typeof value !== "object" || value === null) return null;
  if (!("name" in value) || typeof value.name !== "string") return null;
  if (!("category" in value) || typeof value.category !== "string") return null;
  if (!("code" in value) || typeof value.code !== "number") return null;
  return { name: value.name, category: value.category, code: value.code };
}

/** `GET /api/devices/{id}/scenes`. The server keeps the library in a cache, and an empty list is an answer. */
export async function lightScenes(id: string): Promise<LightScene[]> {
  const body = await request(devicePath(id, "scenes"));
  if (typeof body !== "object" || body === null || !("scenes" in body) || !Array.isArray(body.scenes)) {
    throw new Failure("unreadable");
  }
  return body.scenes.flatMap((item: unknown) => asScene(item) ?? []);
}
