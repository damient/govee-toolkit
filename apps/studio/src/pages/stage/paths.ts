/** `track` is `null` for a scene with no track. */
export interface Pick {
  track: string | null;
  scene: string;
}

/** The room part of the path of a room that the server does not have yet. Server IDs are `room-<n>`. */
export const NEW_ROOM = "new";

/** The pages that open a room of Stage and get the user back with the back link: `?from=<page>`. */
const RETURNS = { dreamview: "/dreamview" } as const;

export type From = keyof typeof RETURNS;

export const stageHref = (room: string, from?: From): string =>
  `/stage/${encodeURIComponent(room)}${from === undefined ? "" : `?from=${from}`}`;

/** The target of the back link of a room: the page of `?from=`, or the list of Stage. */
export function backOfQuery(): string {
  const from = new URLSearchParams(location.search).get("from");
  return from === "dreamview" ? RETURNS.dreamview : "/stage";
}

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
