import { type Look, lookAll, lookStatus, takesLook } from "../../core/look-all.ts";
import { bubble, unpop } from "../../components/popover/popover.ts";
import type { HomeCard } from "./card.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { inList } from "./tools.ts";
import { latest } from "../../core/latest.ts";
import { lightFault } from "../../components/fault/fault.ts";
import { lookPicker } from "./panel/look-picker.ts";

/** Whether a light of `cards` answers and takes a color or a white. */
export const takesColor = (cards: HomeCard[]): boolean => cards.some((card) => takesLook(card.snapshot()));

function took(card: HomeCard, look: Look): void {
  card.clear();
  if (card.on() === false) card.powered({ id: card.found.id, ok: true, error: null }, true);
  card.drawn(null);
  card.update(lookStatus(look));
}

const paint = (cards: HomeCard[], look: Look): Promise<void> =>
  lookAll(cards, look, {
    id: (card) => card.found.id,
    state: (card) => card.snapshot(),
    took,
    gone: (card) => {
      card.settle(null);
    },
    failed: (card, message) => {
      card.fail(lightFault(message));
    },
  });

const failed = (failure: unknown): void => {
  faultToast(failure);
};

/** One color or one white for `cards`, in a bubble at `anchor`. */
export function colorAll(cards: HomeCard[], anchor: HTMLElement): void {
  if (unpop(anchor)) return;
  const lights = cards.flatMap((card) => {
    const state = card.snapshot();
    return state === null ? [] : [{ state, drawn: card.drawingNow() !== null }];
  });
  const send = latest((look: Look) => paint(cards, look), failed);
  const picker = lookPicker(lights, send, failed);
  if (picker === null) return;
  const node = element("div", "home-color");
  node.append(picker);
  bubble({ anchor, node, inline: inList(anchor) });
}
