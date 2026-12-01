// The + button of Stage: import files, or create a scene for a room and a track.

import "../home/scene-form.css";
import { type Track, createScene, library } from "../../core/stage.ts";
import { field, pickAudio } from "../home/scene-form.ts";
import { PLUS, icon } from "../../components/icon/icon.ts";
import type { Room } from "../../core/api.ts";
import { ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { go } from "../../core/router.ts";
import { importTrack } from "../../core/library.ts";
import { liveHref } from "./paths.ts";
import { menu } from "../../components/menu/menu.ts";
import { startImport } from "../library/import.ts";
import { t } from "../../core/i18n.ts";

const IMPORT = "M12 4v12M7 9l5-5 5 5M5 20h14";
/** The value of the option that imports an audio file. */
const ADD = "+add";

function option(value: string, text: string): HTMLOptionElement {
  const node = element("option", "", text);
  node.value = value;
  return node;
}

function roomSelect(rooms: Room[]): HTMLSelectElement {
  const select = element("select", "scene-music");
  select.append(...rooms.map((room) => option(room.id, room.name)));
  return select;
}

function fill(select: HTMLSelectElement, tracks: Track[], value: string): void {
  select.replaceChildren(...tracks.map((track) => option(track.id, track.title)), option(ADD, t("scene.music.add")));
  select.value = tracks.some((track) => track.id === value) ? value : (tracks[0]?.id ?? ADD);
}

/** The option `ADD` imports an audio file and picks the new track. */
function musicSelect(tracks: Track[]): { node: HTMLSelectElement; tracks: () => Track[] } {
  let known = tracks;
  const music = element("select", "scene-music");
  fill(music, known, "");
  let last = music.value === ADD ? "" : music.value;
  music.addEventListener("change", () => {
    if (music.value !== ADD) {
      last = music.value;
      return;
    }
    music.value = last;
    void pickAudio().then(async (file) => {
      if (file === null) return;
      music.disabled = true;
      // The modal checks `ready` on a change: the create waits for the import.
      music.dispatchEvent(new Event("change", { bubbles: true }));
      try {
        const id = await importTrack({ audio: file, scenes: [] });
        known = (await library()).tracks;
        fill(music, known, id);
        last = music.value;
      } catch (failure) {
        faultToast(failure, t("library.import.failed", { name: file.name }));
      } finally {
        music.disabled = false;
        music.dispatchEvent(new Event("change", { bubbles: true }));
      }
    });
  });
  return { node: music, tracks: () => known };
}

/** Ask the room and the track, create the scene, and open it in Stage Live. */
async function createDialog(rooms: Room[]): Promise<void> {
  const tracks = await library().then(
    (read) => read.tracks,
    () => [],
  );
  const room = roomSelect(rooms);
  const music = musicSelect(tracks);
  const form = element("div", "scene-form");
  form.append(field(t("stage.create.room"), room), field(t("scene.music"), music.node));
  const ok = await ask({
    title: t("stage.create.title"),
    content: form,
    ready: () => !music.node.disabled && music.node.value !== ADD,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("stage.create.ok"), value: true, primary: true },
    ],
  });
  if (!ok) return;
  const track = music.tracks().find((item) => item.id === music.node.value);
  if (!track) return;
  try {
    const scene = await createScene(track.id, { name: track.title, room: room.value });
    go(liveHref(room.value, { track: track.id, scene }));
  } catch (error) {
    faultToast(error, t("stage.scene.create.failed"));
  }
}

/** The + menu: Import, and Create a scene. `imported` runs after an import. */
export function addMenu(rooms: Room[], imported: () => void): HTMLElement {
  const add = menu({
    label: t("stage.add"),
    items: [
      { text: t("stage.create"), icon: PLUS, run: () => void createDialog(rooms) },
      { text: t("library.import"), icon: IMPORT, run: () => void startImport(imported) },
    ],
  });
  add.querySelector(".menu-button svg")?.replaceWith(icon(PLUS));
  return add;
}
