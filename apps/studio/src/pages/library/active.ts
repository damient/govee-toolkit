import { activeScene, basicScenes, clearActiveScene, onActiveScene } from "../../core/basic-scenes.ts";
import { type Player, pause, play, playTrack, readState, running } from "../../core/library.ts";
import { onPlayerState, playerState } from "../../shell/player.ts";
import { PAUSE, icon } from "../../components/icon/icon.ts";

/** The active basic scene plays this track: its card is the active one, not the card of the track. */
const claimed = (track: string): boolean => basicScenes().find((scene) => scene.id === activeScene())?.track === track;

function holds(player: Player | null, track: string): player is Player {
  return running(player) && player.track === track && player.scene === null && !claimed(track);
}

function paintTrack(node: HTMLElement): void {
  const player = playerState();
  const held = holds(player, node.dataset["libraryTrack"] ?? "");
  node.classList.toggle("active", held);
  node.classList.toggle("playing", held && player.state === "playing");
  node.classList.toggle("paused", held && player.state === "paused");
}

/** A basic scene that plays takes the mark: a basic scene with no track stops the player, which keeps the Stage scene. */
function paintScene(node: HTMLElement): void {
  const player = playerState();
  const held =
    activeScene() === null &&
    running(player) &&
    (player.track ?? "") === node.dataset["stageTrack"] &&
    player.scene === node.dataset["stageScene"];
  node.classList.toggle("active", held);
}

// One listener for every card: a card that leaves the page leaves no listener behind.
const paintAll = (): void => {
  for (const node of document.querySelectorAll<HTMLElement>("[data-library-track]")) paintTrack(node);
  for (const node of document.querySelectorAll<HTMLElement>("[data-stage-scene]")) paintScene(node);
};
onActiveScene(paintAll);
onPlayerState(paintAll);

export function markTrack(node: HTMLElement, track: string): void {
  node.dataset["libraryTrack"] = track;
  const mark = icon(PAUSE);
  mark.classList.add("library-pause");
  node.querySelector(".library-art > svg:last-child")?.before(mark);
  paintTrack(node);
}

export function markStageScene(node: HTMLElement, track: string | null, scene: string): void {
  node.dataset["stageTrack"] = track ?? "";
  node.dataset["stageScene"] = scene;
  paintScene(node);
}

/** When the player holds `track`, pause the track that plays or resume the track that waits. */
export async function pressTrack(track: string): Promise<Player> {
  const now = await readState();
  if (holds(now, track)) {
    if (now.state === "playing") return pause();
    if (now.state === "paused") return play();
  }
  clearActiveScene();
  return playTrack(track);
}
