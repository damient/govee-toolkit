import { type Player, ofPlayer, running } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";

export async function command(studio: Studio, verb: "play" | "pause" | "stop", players: Player[]): Promise<void> {
  await Promise.all(players.map((player) => studio.request("POST", `/player/${verb}${ofPlayer(player)}`, {})));
}

/**
 * Pauses what plays. With nothing that plays, resumes what is paused, else starts what a stop left loaded.
 * With nothing loaded, does nothing.
 * `wanted` keeps one of the two, and does nothing when the player is there already.
 */
export async function playPause(studio: Studio, wanted: "play" | "pause" | null = null): Promise<void> {
  const players = await studio.readPlayers();
  const by = (state: string): Player[] => players.filter((player) => player.state === state);
  const plays = by("playing").length > 0;
  if (wanted === "pause" || (plays && wanted === null)) {
    await command(studio, "pause", by("playing"));
    return;
  }
  if (plays) return;
  const next = by("paused").length > 0 ? by("paused") : by("stopped").slice(0, 1);
  await command(studio, "play", next);
}

/** Stops every player. A player that plays nothing stays as it is. */
export async function stop(studio: Studio): Promise<void> {
  const players = await studio.readPlayers();
  await command(
    studio,
    "stop",
    players.filter((player) => running(player)),
  );
}

export const isPlaying = (studio: Studio): boolean => studio.players.some((player) => player.state === "playing");
