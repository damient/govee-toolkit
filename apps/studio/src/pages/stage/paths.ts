// The addresses of Stage: `/stage` lists the stages and the scenes, `/stage/<room>` shows one stage.

/** `track` is `null` for a scene with no track. */
export interface Pick {
  track: string | null;
  scene: string;
}

export const stageHref = (room: string): string => `/stage/${encodeURIComponent(room)}`;

/** The stage of `room`, with the scene `pick` open. */
export const sceneHref = (room: string, pick: Pick): string =>
  `${stageHref(room)}?${new URLSearchParams(pick.track === null ? { scene: pick.scene } : { track: pick.track, scene: pick.scene }).toString()}`;

/** The room of the address, or `null` on `/stage`. */
export function roomOfPath(): string | null {
  const match = /^\/stage\/([^/]+)\/?$/u.exec(location.pathname);
  const part = match?.[1];
  if (part === undefined) return null;
  try {
    return decodeURIComponent(part);
  } catch {
    return null;
  }
}

/** The scene of the address: `?track=..&scene=..`, or `?scene=..` for a scene with no track. */
export function pickOfQuery(): Pick | null {
  const query = new URLSearchParams(location.search);
  const scene = query.get("scene");
  return scene === null ? null : { track: query.get("track"), scene };
}
