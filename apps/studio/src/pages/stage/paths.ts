// The addresses of Stage: `/stage` lists the stages and the scenes, `/stage/<room>` shows one stage.

export interface Pick {
  track: string;
  scene: string;
}

export const stageHref = (room: string): string => `/stage/${encodeURIComponent(room)}`;

/** The stage of `room`, with the scene `pick` open. */
export const sceneHref = (room: string, pick: Pick): string =>
  `${stageHref(room)}?${new URLSearchParams({ track: pick.track, scene: pick.scene }).toString()}`;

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

/** The scene of the address: `?track=..&scene=..`. */
export function pickOfQuery(): Pick | null {
  const query = new URLSearchParams(location.search);
  const [track, scene] = [query.get("track"), query.get("scene")];
  return track !== null && scene !== null ? { track, scene } : null;
}
