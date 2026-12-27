import { type Look, lookAll, lookStatus, takesLook } from "../../core/look-all.ts";
import { bubble } from "../../components/popover/popover.ts";
import type { HomeCard } from "./card.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { inList } from "./tools.ts";
import { latest } from "../../core/latest.ts";
import { lightFault } from "../../components/fault/fault.ts";
import { lookPicker } from "../../components/look/look-picker.ts";

export const takesColor = (cards: HomeCard[]): boolean => cards.some((card) => takesLook(card.snapshot()));

function took(card: HomeCard, look: Look): void {
  card.clear();
  if (card.on() === false) card.powered(true);
  card.drawn(null);
  card.update(lookStatus(look));
}

export const misses = {
  id: (card: HomeCard): string => card.found.id,
  gone: (card: HomeCard): void => {
    card.settle(null);
  },
  failed: (card: HomeCard, message: string | null): void => {
    card.fail(lightFault(message));
  },
};

const paint = (cards: HomeCard[], look: Look): Promise<void> =>
  lookAll(cards, look, {
    ...misses,
    state: (card) => card.snapshot(),
    took,
  });

const failed = (failure: unknown): void => {
  faultToast(failure);
};

export function colorAll(cards: HomeCard[], anchor: HTMLElement): void {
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
