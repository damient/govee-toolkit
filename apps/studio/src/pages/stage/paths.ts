// The addresses of Stage: `/stage` lists the stages and the scenes, `/stage/<room>` edits the room,
// and `/stage-live/<room>` edits the scenes of the room on the timeline.

/** `track` is `null` for a scene with no track. */
export interface Pick {
  track: string | null;
  scene: string;
}

export const stageHref = (room: string): string => `/stage/${encodeURIComponent(room)}`;

/** The live editor of `room`, with the scene `pick` open. */
export function liveHref(room: string, pick: Pick | null = null): string {
  const path = `/stage-live/${encodeURIComponent(room)}`;
  if (!pick) return path;
  const query = pick.track === null ? { scene: pick.scene } : { track: pick.track, scene: pick.scene };
  return `${path}?${new URLSearchParams(query).toString()}`;
}

/** The room of the address under `/<base>/`, or `null` on `/<base>`. */
export function roomOfPath(base: "stage" | "stage-live"): string | null {
  const match = new RegExp(`^/${base}/([^/]+)/?$`, "u").exec(location.pathname);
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
