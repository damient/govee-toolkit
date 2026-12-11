import type { Room } from "../../core/api.ts";
import { Failure, request, send } from "../../core/http.ts";
import { TRASH } from "../../components/icon/icon.ts";
import { ask } from "../../components/modal/modal.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { go } from "../../core/router.ts";
import { iconButton } from "../../components/button/button.ts";
import { type Key, t } from "../../core/i18n.ts";

/** What a delete of the room takes with it, as `GET /api/rooms/{id}/links` counts it. */
interface Links {
  scenes: number;
  basic_scenes: number;
  programs: number;
  pads: number;
}

/** The count, the text for one and the text for more than one. */
const PARTS: readonly (readonly [keyof Links, Key, Key])[] = [
  ["scenes", "stage.room.delete.scenes.one", "stage.room.delete.scenes.other"],
  ["basic_scenes", "stage.room.delete.basic.one", "stage.room.delete.basic.other"],
  ["programs", "stage.room.delete.programs.one", "stage.room.delete.programs.other"],
  ["pads", "stage.room.delete.pads.one", "stage.room.delete.pads.other"],
];

const path = (id: string): string => `/api/rooms/${encodeURIComponent(id)}`;

async function linksOf(id: string): Promise<Links> {
  const body = await request(`${path(id)}/links`);
  if (typeof body !== "object" || body === null) throw new Failure("unreadable");
  const read = (key: keyof Links): number => {
    const value: unknown = Reflect.get(body, key);
    if (typeof value !== "number") throw new Failure("unreadable");
    return value;
  };
  return { scenes: read("scenes"), basic_scenes: read("basic_scenes"), programs: read("programs"), pads: read("pads") };
}

/** One line per kind of item that goes, or `undefined` when the room has none. */
function summary(links: Links): HTMLElement | undefined {
  const list = document.createElement("ul");
  list.className = "summary";
  for (const [key, one, other] of PARTS) {
    const count = links[key];
    if (count === 0) continue;
    const item = document.createElement("li");
    item.textContent = t(count === 1 ? one : other, { count: String(count) });
    list.append(item);
  }
  return list.childElementCount > 0 ? list : undefined;
}

/**
 * Ask, then delete the saved room `room` on the server, with what names it. Answers `true` when the room is gone.
 * Throws the failure of the request.
 */
export async function deleteRoom(room: Room): Promise<boolean> {
  const content = summary(await linksOf(room.id));
  const sure = await ask({
    icon: TRASH,
    title: t("library.delete.title", { name: room.name }),
    body: t(content === undefined ? "stage.room.delete.body" : "stage.room.delete.with"),
    ...(content === undefined ? {} : { content }),
    outside: true,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("library.delete"), value: true, primary: true },
    ],
  });
  if (!sure) return false;
  await send(path(room.id), "DELETE", "");
  return true;
}

/** The Delete button of a saved room. The server deletes what names the room with it, and stops what plays there. */
export function trashButton(room: Room): HTMLButtonElement {
  const node = iconButton(TRASH, t("stage.room.delete"), { round: true });
  node.classList.add("stage-danger");
  node.addEventListener("click", () => {
    node.disabled = true;
    deleteRoom(room)
      .then((gone) => {
        if (gone) go("/stage", true, true);
      })
      .catch((failure: unknown) => {
        faultToast(failure, room.name);
      })
      .finally(() => {
        node.disabled = false;
      });
  });
  return node;
}
