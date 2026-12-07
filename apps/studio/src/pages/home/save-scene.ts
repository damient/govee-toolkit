import { addBasicScene, basicScenes, stateOf } from "../../core/basic-scenes.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { ALL } from "./bar.ts";
import type { HomeCard } from "./card.ts";
import { askScene } from "./scene-form.ts";
import { freeName, t } from "../../core/i18n.ts";

function defaultName(): string {
  const all = basicScenes();
  return freeName("scene.default", all.map((scene) => scene.name), all.length + 1);
}

/**
 * Ask a name in a bubble at `anchor`, then save the state of `cards`. `room` is the tab of Home. A light that does not
 * answer goes in with no state.
 */
export async function saveScene(cards: HomeCard[], room: string, anchor: HTMLElement): Promise<void> {
  // The event stream keeps `basicScenes()` current: a read here waits behind the status reads of the cards.
  const fields = await askScene(t("scene.save.title"), { name: defaultName(), repeat: false }, anchor);
  if (fields === null) return;
  const lights = cards.map((card) => stateOf(card.found.id, card.snapshot(), card.drawingNow()));
  try {
    await addBasicScene({ ...fields, ...(room === ALL ? {} : { room }), lights });
    toast({ tone: "success", title: t("scene.saved", { name: fields.name }) });
  } catch (failure) {
    faultToast(failure, fields.name);
  }
}
