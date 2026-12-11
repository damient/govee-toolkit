import { type BasicScene, type LightState, activeScene, addBasicScene, basicScenes, stateOf, updateBasicScene } from "../../core/basic-scenes.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { pop } from "../../components/popover/popover.ts";
import { ALL } from "./bar.ts";
import type { HomeCard } from "./card.ts";
import { askScene } from "./scene-form.ts";
import { inList } from "./tools.ts";
import { freeName, t } from "../../core/i18n.ts";

function defaultName(): string {
  const all = basicScenes();
  return freeName("scene.default", all.map((scene) => scene.name), all.length + 1);
}

/** The active scene, when it holds the lights of `room`: an update replaces its lights with the lights shown. */
function activeOf(room: string): BasicScene | null {
  const id = activeScene();
  const scene = basicScenes().find((item) => item.id === id);
  return scene !== undefined && (scene.room ?? ALL) === room ? scene : null;
}

async function addScene(lights: LightState[], room: string): Promise<void> {
  // The event stream keeps `basicScenes()` current: a read here waits behind the status reads of the cards.
  const fields = await askScene(t("scene.save.title"), { name: defaultName(), repeat: false });
  if (fields === null) return;
  try {
    await addBasicScene({ ...fields, ...(room === ALL ? {} : { room }), lights });
    toast({ tone: "success", title: t("scene.saved", { name: fields.name }) });
  } catch (failure) {
    faultToast(failure, fields.name);
  }
}

async function updateScene(scene: BasicScene, lights: LightState[]): Promise<void> {
  const { id, ...rest } = scene;
  try {
    await updateBasicScene(id, { ...rest, lights });
    toast({ tone: "success", title: t("scene.updated", { name: scene.name }) });
  } catch (failure) {
    faultToast(failure, scene.name);
  }
}

/** `room` is the tab of Home. A light that does not answer goes in with no state. */
export async function saveScene(cards: HomeCard[], room: string, anchor: HTMLElement): Promise<void> {
  const lights = cards.map((card) => stateOf(card.found.id, card.snapshot(), card.drawingNow()));
  const active = activeOf(room);
  if (active === null) {
    await addScene(lights, room);
    return;
  }
  const choice = await pop<"new" | "update" | "cancel">({
    anchor,
    inline: inList(anchor),
    title: t("scene.save.title"),
    dismissed: "cancel",
    actions: [
      { label: t("scene.save.new"), value: "new" },
      { label: t("scene.save.update", { name: active.name }), value: "update", primary: true },
    ],
  });
  if (choice === "update") await updateScene(active, lights);
  if (choice === "new") await addScene(lights, room);
}
