import { type BasicScene, type LightState, activeScene, addBasicScene, basicScenes, stateOf, updateBasicScene } from "../../core/basic-scenes.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { pop } from "../../components/popover/popover.ts";
import { ALL } from "./bar.ts";
import type { HomeCard } from "./card.ts";
import { askScene } from "../../components/scene-form/scene-form.ts";
import type { LightChoice } from "../../components/scene-form/scene-lights.ts";
import { inList } from "./tools.ts";
import { freeName, t } from "../../core/i18n.ts";

function defaultName(): string {
  const all = basicScenes();
  return freeName("scene.default", all.map((scene) => scene.name), all.length + 1);
}

/** An update replaces the lights of the active scene with the chosen lights shown. */
function activeOf(room: string): BasicScene | null {
  const id = activeScene();
  const scene = basicScenes().find((item) => item.id === id);
  return scene !== undefined && (scene.room ?? ALL) === room ? scene : null;
}

/** A light with no state gives a play nothing to send, so the list shows the lights that answer. */
function choicesOf(cards: HomeCard[], checked: (card: HomeCard) => boolean): LightChoice[] {
  return cards
    .filter((card) => card.snapshot() !== null)
    .map((card) => ({ id: card.found.id, name: card.name, family: card.found.family, category: card.found.category, sku: card.found.sku, checked: checked(card) }));
}

const only = (lights: LightState[], chosen: string[] | undefined): LightState[] =>
  lights.filter((light) => chosen?.includes(light.device) === true);

async function addScene(cards: HomeCard[], lights: LightState[], room: string): Promise<void> {
  // The event stream keeps `basicScenes()` current: a read here waits behind the status reads of the cards.
  const choices = choicesOf(cards, () => true);
  const start = { name: defaultName(), repeat: false, ...(room === ALL ? {} : { room }) };
  const asked = await askScene(t("scene.save.title"), start, choices);
  if (asked === null) return;
  const { chosen, ...fields } = asked;
  try {
    await addBasicScene({ ...fields, lights: only(lights, chosen) });
    toast({ tone: "success", title: t("scene.saved", { name: fields.name }) });
  } catch (failure) {
    faultToast(failure, fields.name);
  }
}

/** A light of the scene that does not answer keeps its saved state. */
async function updateScene(scene: BasicScene, cards: HomeCard[], lights: LightState[]): Promise<void> {
  const held = new Set(scene.lights.map((light) => light.device));
  const choices = choicesOf(cards, (card) => held.has(card.found.id));
  const asked = await askScene(t("scene.edit.title", { name: scene.name }), scene, choices);
  if (asked === null) return;
  const { id, room: _room, track: _track, repeat: _repeat, ...kept } = scene;
  const { chosen, ...fields } = asked;
  const listed = new Set(choices.map((choice) => choice.id));
  const away = scene.lights.filter((light) => !listed.has(light.device));
  const next = [...only(lights, chosen), ...away];
  try {
    await updateBasicScene(id, { ...kept, ...fields, lights: next });
    toast({ tone: "success", title: t("scene.updated", { name: fields.name }) });
  } catch (failure) {
    faultToast(failure, fields.name);
  }
}

/** `room` is the tab of Home. A light that does not answer goes in with no state. */
export async function saveScene(cards: HomeCard[], room: string, anchor: HTMLElement): Promise<void> {
  const lights = cards.map((card) => stateOf(card.found.id, card.snapshot(), card.drawingNow()));
  const active = activeOf(room);
  if (active === null) {
    await addScene(cards, lights, room);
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
  if (choice === "update") await updateScene(active, cards, lights);
  if (choice === "new") await addScene(cards, lights, room);
}
