import type { Fixture } from "../../../core/stage.ts";
import { type Member, changed, checkpoint, device, label, light, state } from "./model.ts";
import { identify } from "../../../core/api.ts";
import { identifyButton } from "../../setup/light.ts";
import { type MenuItem, menu } from "../../../components/menu/menu.ts";
import { BULB, CHECK, SEARCH, icon } from "../../../components/icon/icon.ts";
import { t } from "../../../core/i18n.ts";

const SWAP = "M7 4 3 8l4 4M3 8h14M17 12l4 4-4 4M21 16H7";

const name = (f: Fixture): string => f.name ?? f.sku ?? f.id;
const placed = (f: Fixture): number => (light(f.id) ? 0 : 1);

/** The known lights of the model of `id`, `id` excepted: the lights placed in the room first, then the others, each part sorted by name. */
function twins(id: string, all: Fixture[]): Fixture[] {
  const sku = device(id)?.sku ?? null;
  if (sku === null) return [];
  const every = [...all, ...state.devices.filter((d) => !all.some((f) => f.id === d.id))];
  const list = every.filter((f) => f.sku === sku && f.id !== id);
  list.sort((a, b) => placed(a) - placed(b) || name(a).localeCompare(name(b), undefined, { numeric: true }));
  return list;
}

/**
 * Give the place of `from` to `to`.
 * - A placed light of the room takes the place of `from`, and `from` takes its place.
 * - Another light takes the place of `from`, and `from` leaves the room.
 */
export function swap(from: string, to: Fixture): void {
  const here = light(from);
  if (!here) return;
  checkpoint();
  const there = light(to.id);
  if (there) there.device = from;
  else {
    state.away = state.away.filter((l) => l.device !== to.id);
    const member = state.devices.some((d) => d.id === to.id);
    state.devices = member ? state.devices.filter((d) => d.id !== from) : state.devices.map((d) => (d.id === from ? to : d));
  }
  here.device = to.id;
  const rename = (m: Member): Member => {
    if (m.kind !== "light") return m;
    if (m.id === from) return { kind: "light", id: to.id };
    if (there && m.id === to.id) return { kind: "light", id: from };
    return m;
  };
  state.group = state.group.map(rename);
  if (state.selection) state.selection = rename(state.selection);
  changed();
}

/** A menu of the lights of the same model. A light placed in the room carries a check, and a pick swaps the two places. `null` when there is none. */
export function swapMenu(id: string, all: Fixture[]): HTMLElement | null {
  const others = twins(id, all);
  if (others.length === 0) return null;
  return menu({
    label: t("stage.light.swap"),
    icon: SWAP,
    items: others.map((f) => {
      const item: MenuItem = {
        text: name(f),
        icon: BULB,
        run: () => {
          swap(id, f);
        },
      };
      if (light(f.id)) item.trailing = CHECK;
      return item;
    }),
  });
}

export function findButton(id: string): HTMLButtonElement {
  return identifyButton(() => identify(id), label(id), () => [icon(SEARCH)]);
}
