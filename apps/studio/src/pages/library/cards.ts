import {
  type EffectModule,
  type Track,
  deleteEffect,
  deleteTrack,
  effectFile,
  type Player,
} from "../../core/library.ts";
import { STAR, TRASH, icon, PLAY } from "../../components/icon/icon.ts";
import { type MenuItem, menu } from "../../components/menu/menu.ts";
import { type Key, t } from "../../core/i18n.ts";
import { ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { notifyPlayer } from "../../shell/player.ts";
import { type Preset, deletePreset } from "../../core/presets.ts";
import type { LightState } from "../../core/basic-scenes.ts";
import { snapshot } from "../home/panel/presets.ts";
import { seededArt } from "../../components/scene-art/scene-art.ts";
import { markTrack, pressTrack } from "./active.ts";

export const MUSIC = "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z";
export const MODULE = "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5";
const EXPORT = "M12 4v12M7 11l5 5 5-5M5 20h14";

/** What a card needs from the page. */
export interface Context {
  /** The name of a light, or its ID when the list does not hold it. */
  light: (id: string) => string;
  /** Read the library again. */
  reload: () => void;
  /** The states that a scene of this page sent and the lights took. The events of the server skip this page. */
  played?: (lights: LightState[]) => void;
}

/** A card that plays: the whole card is the button. */
export interface Play {
  label: string;
  run: () => Promise<Player>;
}

function playable(art: HTMLElement, text: HTMLElement, play: Play, name: string): HTMLButtonElement {
  const button = element("button", "library-play");
  button.type = "button";
  button.setAttribute("aria-label", play.label);
  art.append(icon(PLAY));
  button.append(art, text);
  button.addEventListener("click", () => {
    button.disabled = true;
    play
      .run()
      .then(notifyPlayer, (failure: unknown) => {
        faultToast(failure, name);
      })
      .finally(() => {
        button.disabled = false;
      });
  });
  return button;
}

/** How long a touch holds a card to open its menu, in milliseconds. */
const HOLD = 500;
/** How far a touch moves before it is a scroll and not a hold, in pixels. */
const SLOP = 10;

/** On a touch screen, a long press opens the menu of the card. The click that ends the press then plays nothing. */
function longPress(li: HTMLElement, more: HTMLElement): void {
  let timer = 0;
  let pressing = false;
  let fired = false;
  let start = [0, 0];
  const cancel = (): void => {
    pressing = false;
    window.clearTimeout(timer);
  };
  const open = (): void => {
    cancel();
    more.querySelector<HTMLButtonElement>(".menu-button")?.click();
    // After the click above, which the capture below must let through.
    fired = true;
  };
  li.addEventListener("pointerdown", (event) => {
    fired = false;
    if (event.pointerType !== "touch" || (event.target instanceof Node && more.contains(event.target))) return;
    pressing = true;
    start = [event.clientX, event.clientY];
    timer = window.setTimeout(open, HOLD);
  });
  li.addEventListener("pointermove", (event) => {
    if (pressing && Math.hypot(event.clientX - (start[0] ?? 0), event.clientY - (start[1] ?? 0)) > SLOP) cancel();
  });
  for (const type of ["pointerup", "pointercancel"]) li.addEventListener(type, cancel);
  // The browser can show its own menu first: the hold opens the menu of the card at once.
  li.addEventListener("contextmenu", (event) => {
    if (!pressing && !fired) return;
    event.preventDefault();
    if (pressing) open();
  });
  li.addEventListener(
    "click",
    (event) => {
      if (!fired) return;
      fired = false;
      event.preventDefault();
      event.stopPropagation();
    },
    true,
  );
}

/** A white `glyph` over the picture of a card, which gives way to Play on hover. */
function glyphOver(node: HTMLElement, glyph: string): void {
  const mark = icon(glyph);
  mark.classList.add("library-glyph");
  node.querySelector(".library-art > .scene-art")?.after(mark);
}

/** A card that opens `href`: the whole card is the link. `glyph` goes over a picture, and `more` is the menu of the card. */
export function linkCard(mark: string | HTMLElement, name: string, meta: string, href: string, glyph?: string, more?: HTMLElement): HTMLLIElement {
  const li = element("li", "library-card halo");
  const link = element("a", "library-link");
  link.href = href;
  const art = element("span", "library-art");
  art.append(typeof mark === "string" ? icon(mark) : mark);
  const text = element("div", "library-text");
  const label = element("span", "library-name", name);
  label.title = name;
  text.append(label);
  if (meta !== "") text.append(element("span", "library-meta", meta));
  link.append(art, text);
  li.append(link);
  if (glyph !== undefined) glyphOver(li, glyph);
  if (more !== undefined) {
    more.classList.add("library-menu");
    li.append(more);
    longPress(li, more);
  }
  return li;
}

export function card(mark: string | HTMLElement, name: string, meta: string, more: HTMLElement, play?: Play): HTMLLIElement {
  const li = element("li", "library-card halo");
  const art = element("span", "library-art");
  art.append(typeof mark === "string" ? icon(mark) : mark);
  const text = element("div", "library-text");
  const label = element("span", "library-name", name);
  // The name can overflow the card.
  label.title = name;
  text.append(label, element("span", "library-meta", meta));
  more.classList.add("library-menu");
  if (play === undefined) li.append(art, text, more);
  else li.append(playable(art, text, play, name), more);
  longPress(li, more);
  return li;
}

/**
 * The star at the top left of a scene card: a click adds the scene to the favorites or takes it out, with no form.
 * `toggle` writes the change, and the new list draws the card again.
 */
export function starButton(on: boolean, toggle: () => Promise<void>): HTMLButtonElement {
  const button = element("button", on ? "library-star on" : "library-star");
  button.type = "button";
  const text = t(on ? "scene.favorite.remove" : "scene.favorite.add");
  button.setAttribute("aria-label", text);
  button.setAttribute("aria-pressed", String(on));
  button.title = text;
  button.append(icon(STAR));
  button.addEventListener("click", () => {
    button.disabled = true;
    void toggle().finally(() => {
      button.disabled = false;
    });
  });
  return button;
}

/** Put `end` at the right of the name of `node`: a music note, a SKU. */
export function nameEnd(node: HTMLElement, end: Element): void {
  const name = node.querySelector(".library-name");
  if (name === null) return;
  const row = element("span", "library-title");
  end.classList.add("library-end");
  name.replaceWith(row);
  row.append(name, end);
}

/** Ask, then run `remove`. A failure shows in a toast named `name`. */
async function confirmDelete(name: string, body: Key, remove: () => Promise<void>, context: Context): Promise<void> {
  const sure = await ask({
    icon: TRASH,
    title: t("library.delete.title", { name }),
    body: t(body),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("library.delete"), value: true, primary: true },
    ],
  });
  if (!sure) return;
  try {
    await remove();
    context.reload();
  } catch (failure) {
    faultToast(failure, name);
  }
}

export const deleteItem = (name: string, body: Key, remove: () => Promise<void>, context: Context): MenuItem => ({
  text: t("library.delete"),
  icon: TRASH,
  tone: "danger",
  run: () => void confirmDelete(name, body, remove, context),
});

export const actions = (name: string, ...items: MenuItem[]): HTMLElement => menu({ label: t("library.actions", { name }), items, above: true });

export function trackCard(track: Track, context: Context): HTMLLIElement {
  const more = actions(track.title, deleteItem(track.title, "library.delete.track", () => deleteTrack(track.id), context));
  const play = { label: t("library.play.name", { name: track.title }), run: () => pressTrack(track.id) };
  const broken = track.error !== null;
  const node = card(seededArt(track.id), track.title, broken ? t("library.broken") : "", more, broken ? undefined : play);
  glyphOver(node, MUSIC);
  if (!broken) markTrack(node, track.id);
  return node;
}

function download(module: EffectModule): void {
  const link = document.createElement("a");
  link.href = effectFile(module.id);
  link.download = `${module.id}.luau`;
  link.click();
}

export function effectCard(module: EffectModule, context: Context): HTMLLIElement {
  const meta = module.error === null ? "" : t("library.broken");
  const save: MenuItem = { text: t("library.export"), icon: EXPORT, run: () => { download(module); } };
  const remove = deleteItem(module.name, "library.delete.effect", () => deleteEffect(module.id), context);
  return card(MODULE, module.name, meta, actions(module.name, save, remove));
}

export function presetCard(preset: Preset, context: Context): HTMLLIElement {
  // The colors of the preset fill the art, blurred like the picture of a scene.
  const art = element("span", "scene-art");
  const snap = snapshot(preset, null);
  snap.classList.add("library-snap");
  art.append(snap);
  const remove = deleteItem(preset.name, "panel.preset.delete.body", () => deletePreset(preset.id), context);
  const node = card(art, preset.name, "", actions(preset.name, remove));
  nameEnd(node, element("span", "library-sku", preset.sku));
  return node;
}
