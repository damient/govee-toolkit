/** `track` is `null` for a scene with no track. */
export interface Pick {
  track: string | null;
  scene: string;
}

/** Server IDs are `room-<n>`. */
export const NEW_ROOM = "new";

/** `?from=<page>` returns the user there with the back link. */
const RETURNS = { live: "/live" } as const;

export type From = keyof typeof RETURNS;

export const stageHref = (room: string, from?: From): string =>
  `/stage/${encodeURIComponent(room)}${from === undefined ? "" : `?from=${from}`}`;

export function backOfQuery(): string {
  const from = new URLSearchParams(location.search).get("from");
  return from === "live" ? RETURNS.live : "/stage";
}

export function liveHref(room: string, pick: Pick | null = null): string {
  const path = `/stage-live/${encodeURIComponent(room)}`;
  if (!pick) return path;
  const query = pick.track === null ? { scene: pick.scene } : { track: pick.track, scene: pick.scene };
  return `${path}?${new URLSearchParams(query).toString()}`;
}

/** The scene of the address: `?track=..&scene=..`, or `?scene=..` for a scene with no track. */
export function pickOfQuery(): Pick | null {
  const query = new URLSearchParams(location.search);
  const scene = query.get("scene");
  return scene === null ? null : { track: query.get("track"), scene };
}
