import { addBasicScene, basicScenes, loadBasicScenes, stateOf } from "../../core/basic-scenes.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { ALL } from "./bar.ts";
import type { HomeCard } from "./card.ts";
import { askScene } from "./scene-form.ts";
import { t } from "../../core/i18n.ts";

function defaultName(): string {
  const taken = new Set(basicScenes().map((scene) => scene.name));
  let n = basicScenes().length + 1;
  while (taken.has(t("scene.default", { n: String(n) }))) n += 1;
  return t("scene.default", { n: String(n) });
}

/** Ask a name, then save the state of `cards`. `room` is the tab of Home. A light that does not answer goes in with no state. */
export async function saveScene(cards: HomeCard[], room: string): Promise<void> {
  // The default name counts the scenes of the server.
  await loadBasicScenes().catch(() => null);
  const fields = await askScene(t("scene.save.title"), { name: defaultName(), repeat: false });
  if (fields === null) return;
  const lights = cards.map((card) => stateOf(card.found.id, card.snapshot(), card.drawingNow()));
  try {
    await addBasicScene({ ...fields, ...(room === ALL ? {} : { room }), lights });
    toast({ tone: "success", title: t("scene.saved", { name: fields.name }) });
  } catch (failure) {
    faultToast(failure, fields.name);
  }
}
