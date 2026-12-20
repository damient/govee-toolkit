import "./scene-form.css";
import { type Track, importTrack, library } from "../../core/library.ts";
import { NAME_MAX } from "../../core/basic-scenes.ts";
import { type Modal, ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { PAUSE, icon, PLAY } from "../../components/icon/icon.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { type LightChoice, lightPicker } from "./scene-lights.ts";
import { roomOf, roomSelect } from "../library/room-select.ts";
import { rooms } from "../../core/api.ts";

export interface SceneFields {
  name: string;
  /** No room: the scene belongs to every room. */
  room?: string;
  /** No track: the scene sets the lights alone. */
  track?: string;
  repeat: boolean;
  favorite?: boolean;
}

/** `chosen` holds the IDs of the checked lights, only when `askScene` gets `lights`. */
export type AskedScene = SceneFields & { chosen?: string[] };

const NONE = "";
const ADD = "+add";
const AUDIO = ".mp3,.wav,.flac,.ogg,.m4a";

export function field(label: string, control: HTMLElement): HTMLLabelElement {
  const wrap = element("label", "scene-field");
  wrap.append(element("span", "scene-label", label), control);
  return wrap;
}

export function nameInput(value: string): HTMLInputElement {
  const input = element("input", "scene-name");
  input.value = value;
  input.maxLength = NAME_MAX;
  // `showModal` focuses the first button without it, and Enter then answers that button.
  input.autofocus = true;
  input.addEventListener("input", () => {
    input.dispatchEvent(new Event("change", { bubbles: true }));
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    input.closest("dialog, .popover")?.querySelector<HTMLButtonElement>(".button.primary:not(:disabled)")?.click();
  });
  requestAnimationFrame(() => {
    input.select();
  });
  return input;
}

function option(id: string, text: string): HTMLOptionElement {
  const node = element("option", "", text);
  node.value = id;
  return node;
}

function fill(select: HTMLSelectElement, tracks: Track[], value: string): void {
  const usable = tracks.filter((track) => track.error === null);
  select.replaceChildren(
    option(NONE, t("scene.music.none")),
    ...usable.map((track) => option(track.id, track.title)),
    option(ADD, t("scene.music.add")),
  );
  select.value = usable.some((track) => track.id === value) ? value : NONE;
}

export function pickAudio(): Promise<File | null> {
  const input = element("input", "");
  input.type = "file";
  input.accept = AUDIO;
  return new Promise((resolve) => {
    input.addEventListener("change", () => {
      resolve(input.files?.[0] ?? null);
    });
    input.addEventListener("cancel", () => {
      resolve(null);
    });
    input.click();
  });
}

function repeatChoice(repeat: boolean): { node: HTMLElement; value: () => boolean } {
  const group = element("div", "seg scene-repeat");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", t("scene.repeat"));
  const radios = [false, true].map((loop) => {
    const label = element("label", "");
    const input = element("input", "");
    input.type = "radio";
    input.name = "scene-repeat";
    input.checked = loop === repeat;
    label.append(input, t(loop ? "scene.repeat.loop" : "scene.repeat.once"));
    group.append(label);
    return input;
  });
  return { node: group, value: () => radios[1]?.checked === true };
}

/** The select keeps `start` and stays disabled until `tracks` answers: the modal opens before the library. */
function musicSelect(tracks: Promise<Track[]>, start: string, loop: HTMLElement): { node: HTMLSelectElement; importing: () => boolean } {
  const music = element("select", "scene-music");
  let importing = false;
  music.replaceChildren(option(start, t(start === NONE ? "scene.music.none" : "loading.label")));
  music.disabled = true;
  loop.hidden = start === NONE;
  let last = start;
  void tracks.then((list) => {
    fill(music, list, last);
    last = music.value;
    loop.hidden = music.value === NONE;
    music.disabled = false;
    music.dispatchEvent(new Event("change", { bubbles: true }));
  });
  music.addEventListener("change", () => {
    if (music.disabled) return;
    if (music.value !== ADD) {
      last = music.value;
      loop.hidden = music.value === NONE;
      return;
    }
    music.value = last;
    void pickAudio().then(async (file) => {
      if (file === null) return;
      importing = true;
      music.disabled = true;
      // The modal checks `ready` on a change: the save waits for the import.
      music.dispatchEvent(new Event("change", { bubbles: true }));
      try {
        const id = await importTrack({ audio: file, scenes: [] });
        fill(music, (await library()).tracks, id);
        last = music.value;
        loop.hidden = music.value === NONE;
      } catch (failure) {
        faultToast(failure, t("library.import.failed", { name: file.name }));
      } finally {
        importing = false;
        music.disabled = false;
        music.dispatchEvent(new Event("change", { bubbles: true }));
      }
    });
  });
  return { node: music, importing: () => importing };
}

/** Plays the track of `music` in this browser, apart from the player. `stop` ends it. */
function listenButton(music: HTMLSelectElement): { node: HTMLButtonElement; stop: () => void } {
  const audio = new Audio();
  const node = element("button", "icon-button scene-listen");
  node.type = "button";
  const tip = tooltip(node, "");
  const show = (): void => {
    const label = t(audio.paused ? "scene.listen" : "scene.listen.pause");
    node.replaceChildren(icon(audio.paused ? PLAY : PAUSE));
    node.setAttribute("aria-label", label);
    tip(label);
    node.disabled = music.value === NONE || music.value === ADD || music.disabled;
  };
  const stop = (): void => {
    audio.pause();
    audio.removeAttribute("src");
    show();
  };
  node.addEventListener("click", () => {
    if (!audio.paused) {
      audio.pause();
      return;
    }
    if (audio.getAttribute("src") === null) audio.src = `/api/library/tracks/${encodeURIComponent(music.value)}/audio`;
    audio.play().catch((failure: unknown) => {
      faultToast(failure, t("scene.listen"));
    });
  });
  for (const event of ["play", "pause", "ended"]) audio.addEventListener(event, show);
  music.addEventListener("change", stop);
  show();
  return { node, stop };
}

function favoriteSwitch(on: boolean): { node: HTMLElement; value: () => boolean } {
  const row = element("div", "switch-row");
  const label = element("span", "scene-label", t("scene.favorite.add"));
  label.id = "scene-favorite";
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-labelledby", label.id);
  toggle.setAttribute("aria-checked", String(on));
  toggle.addEventListener("click", () => {
    toggle.setAttribute("aria-checked", String(toggle.getAttribute("aria-checked") !== "true"));
  });
  row.append(toggle, label);
  return { node: row, value: () => toggle.getAttribute("aria-checked") === "true" };
}

/** The select stays disabled until the rooms load, and hides when there is no room. */
function roomField(start: string | undefined): { node: HTMLElement; select: () => HTMLSelectElement } {
  let select = roomSelect([], null, () => {});
  select.disabled = true;
  const node = field(t("stage.room"), select);
  node.hidden = true;
  void rooms().then(
    (list) => {
      const next = roomSelect(list, start ?? null, () => {});
      select.replaceWith(next);
      select = next;
      node.hidden = list.length === 0;
    },
    () => null,
  );
  return { node, select: () => select };
}

/** `null` on a cancel. `lights` adds a check box per light. */
export async function askScene(title: string, start: SceneFields, lights?: LightChoice[]): Promise<AskedScene | null> {
  const tracks = library().then(
    (read) => read.tracks,
    () => [],
  );
  const name = nameInput(start.name);
  const repeat = repeatChoice(start.repeat);
  const loop = field(t("scene.repeat"), repeat.node);
  const select = musicSelect(tracks, start.track ?? NONE, loop);
  const music = select.node;
  const listen = listenButton(music);
  const row = element("div", "scene-field");
  const label = element("label", "scene-label", t("scene.music"));
  music.id = "scene-music";
  label.htmlFor = music.id;
  const line = element("div", "scene-row");
  line.append(music, listen.node);
  row.append(label, line);
  const form = element("div", "scene-form");
  const favorite = favoriteSwitch(start.favorite === true);
  const room = roomField(start.room);
  form.append(field(t("scene.name"), name), room.node, row, loop, favorite.node);
  const picker = lights === undefined ? null : lightPicker(lights);
  if (picker !== null) form.append(picker.node);
  const spec: Modal<boolean> = {
    title,
    content: form,
    ready: () => name.value.trim() !== "" && !select.importing() && (picker === null || picker.chosen().length > 0),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("scene.save"), value: true, primary: true },
    ],
  };
  const saved = await ask(spec);
  listen.stop();
  if (!saved) return null;
  const track = music.value === NONE || music.value === ADD ? undefined : music.value;
  const repeats = track !== undefined && repeat.value();
  const place = roomOf(room.select());
  const fields: SceneFields = {
    name: name.value.trim(),
    ...(place === null ? {} : { room: place }),
    ...(track === undefined ? {} : { track }),
    repeat: repeats,
    favorite: favorite.value(),
  };
  return picker === null ? fields : { ...fields, chosen: picker.chosen() };
}
