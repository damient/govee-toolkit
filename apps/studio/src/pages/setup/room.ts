import { type Found, type Room, identify, labelOf } from "../../core/api.ts";
import { familyIcon } from "../../components/family/family.ts";
import { menu } from "../../components/menu/menu.ts";
import { t } from "../../core/i18n.ts";
import { CLOSE, EDIT, SEARCH, TRASH, icon } from "../../components/icon/icon.ts";
import { iconButton } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
import { identifyButton } from "./light.ts";

export interface RoomActions {
  /** Answer an error to show, or `null` when the name is kept. */
  rename: (name: string) => string | null;
  remove: () => void;
  /** Take the light `id` out of the room. */
  take: (id: string) => void;
  /** Make a chip of a light: the step gives it the drag and the pick. */
  chip: (light: Found, room: number) => HTMLElement;
}

export function chipFace(light: Found): HTMLElement[] {
  const mark = element("span", "chip-icon");
  mark.append(familyIcon(light));
  return [mark, element("span", "chip-label", labelOf(light))];
}

export const byLabel = (a: Found, b: Found): number => labelOf(a).localeCompare(labelOf(b), undefined, { numeric: true });

/** `undefined` while the light has not answered the status request. */
export type Answer = boolean | undefined;

/** The dot of `id`: grey with a pulse while the status request runs, green when the light answers. */
export function stateDot(id: string, answer: Answer): HTMLElement {
  const text = t(answer === undefined ? "light.checking" : answer ? "home.light.online" : "light.offline");
  const dot = element("span", answer === undefined ? "chip-dot checking" : answer ? "chip-dot online" : "chip-dot");
  dot.dataset.dot = id;
  dot.tabIndex = 0;
  dot.setAttribute("role", "img");
  dot.setAttribute("aria-label", text);
  tooltip(dot, text);
  return dot;
}

export function findButton(light: Found): HTMLButtonElement {
  const find = identifyButton(() => identify(light.id), labelOf(light), () => [icon(SEARCH)]);
  find.classList.add("chip-find");
  find.dataset.nodrag = "";
  find.addEventListener("click", (event) => {
    event.stopPropagation();
  });
  return find;
}

/** A name field. Enter and a click out keep the name, Esc cancels. `done` gets `null` on a cancel. */
export function nameInput(value: string, done: (name: string | null) => void): HTMLInputElement {
  const input = element("input", "room-input");
  input.value = value;
  input.maxLength = 64;
  input.placeholder = t("setup.rooms.placeholder");
  input.setAttribute("aria-label", t("setup.rooms.name"));
  let over = false;
  const finish = (name: string | null): void => {
    if (over) return;
    over = true;
    done(name);
  };
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") finish(input.value.trim());
    if (event.key === "Escape") finish(null);
  });
  input.addEventListener("blur", () => {
    finish(input.value.trim());
  });
  return input;
}

function head(room: Room, actions: RoomActions): HTMLElement {
  const row = element("div", "room-head");
  const error = element("p", "room-error");
  error.hidden = true;
  const edit = (): void => {
    const input = nameInput(room.name, (name) => {
      const problem = name === null || name === "" ? null : actions.rename(name);
      error.hidden = problem === null;
      error.textContent = problem ?? "";
      show();
    });
    row.replaceChildren(input);
    input.focus();
    input.select();
  };
  const show = (): void => {
    const count = room.devices.length;
    const badge = element("span", "room-count", String(count));
    badge.setAttribute("aria-label", t(count === 1 ? "setup.rooms.count.one" : "setup.rooms.count.other", { count: String(count) }));
    const actionsMenu = menu({
      label: t("setup.rooms.menu"),
      items: [
        { text: t("setup.rooms.rename"), icon: EDIT, run: edit },
        { text: t("setup.rooms.delete"), icon: TRASH, run: actions.remove, tone: "danger" },
      ],
    });
    row.replaceChildren(element("h3", "room-name", room.name), badge, actionsMenu);
  };
  show();
  const wrap = element("div", "room-top");
  wrap.append(row, error);
  return wrap;
}

/** `index` is the place of the room in the draft. */
export function roomCard(room: Room, index: number, lights: Map<string, Found>, actions: RoomActions): HTMLElement {
  const card = element("section", "room-card");
  card.dataset.drop = String(index);
  const list = element("div", "room-lights");
  const placed = room.devices.flatMap((id) => lights.get(id) ?? []);
  placed.sort(byLabel);
  for (const light of placed) {
    const id = light.id;
    const chip = actions.chip(light, index);
    const take = iconButton(CLOSE, t("setup.rooms.remove", { name: labelOf(light), room: room.name }));
    take.classList.add("chip-take");
    take.dataset.nodrag = "";
    take.addEventListener("click", (event) => {
      event.stopPropagation();
      actions.take(id);
    });
    chip.append(take);
    list.append(chip);
  }
  if (list.childElementCount === 0) list.append(element("p", "room-drop", t("setup.rooms.drop")));
  card.append(head(room, actions), list);
  return card;
}
