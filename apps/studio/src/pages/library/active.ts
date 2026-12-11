import { clearActiveScene, onActiveScene } from "../../core/basic-scenes.ts";
import { type Player, pause, play, playTrack, readState } from "../../core/library.ts";
import { type Mark, holdsTrack, stageMark, trackMark } from "../../core/marks.ts";
import { onPlayerState, playerState } from "../../shell/player.ts";
import { PAUSE, icon } from "../../components/icon/icon.ts";

export function paintMark(node: HTMLElement, mark: Mark): void {
  node.classList.toggle("active", mark.active);
  node.classList.toggle("playing", mark.playing);
  node.classList.toggle("paused", mark.paused);
}

function paintTrack(node: HTMLElement): void {
  paintMark(node, trackMark(playerState(), node.dataset["libraryTrack"] ?? ""));
}

function paintScene(node: HTMLElement): void {
  const track = node.dataset["stageTrack"] ?? "";
  paintMark(node, stageMark(playerState(), track === "" ? null : track, node.dataset["stageScene"] ?? ""));
}

// One listener for every card: a card that leaves the page leaves no listener behind.
const paintAll = (): void => {
  for (const node of document.querySelectorAll<HTMLElement>("[data-library-track]")) paintTrack(node);
  for (const node of document.querySelectorAll<HTMLElement>("[data-stage-scene]")) paintScene(node);
};
onActiveScene(paintAll);
onPlayerState(paintAll);

/** The Pause glyph of a card that the player holds, before the play glyph. */
function pauseGlyph(node: HTMLElement): void {
  const mark = icon(PAUSE);
  mark.classList.add("library-pause");
  node.querySelector(".library-art > svg:last-child")?.before(mark);
}

export function markTrack(node: HTMLElement, track: string): void {
  node.dataset["libraryTrack"] = track;
  pauseGlyph(node);
  paintTrack(node);
}

export function markStageScene(node: HTMLElement, track: string | null, scene: string): void {
  node.dataset["stageTrack"] = track ?? "";
  node.dataset["stageScene"] = scene;
  pauseGlyph(node);
  paintScene(node);
}

/** When the player holds `track`, pause the track that plays or resume the track that waits. */
export async function pressTrack(track: string): Promise<Player> {
  const now = await readState();
  if (holdsTrack(now, track)) {
    if (now.state === "playing") return pause();
    if (now.state === "paused") return play();
  }
  clearActiveScene();
  return playTrack(track);
}
