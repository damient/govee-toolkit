// The form that adds an action: what it runs, and the scene, the track or the level.

import { t } from "../../core/i18n.ts";
import { type NewAction, type Remote, type Run, addAction } from "../../core/remote.ts";
import { CHOICES, type Choice, KINDS, type Target, type Targets } from "./targets.ts";
import { PLUS } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { element } from "../../core/dom.ts";

const isChoice = (value: string): value is Choice => CHOICES.some((choice) => choice === value);

/** The value of an option of a Stage scene: the track and the scene. */
const keyOf = (item: Target): string => JSON.stringify([item.track, item.id]);

function listOf(choice: Choice, known: Targets): Target[] {
  if (choice === "basic_scene") return known.basic;
  if (choice === "stage_scene") return known.stage;
  return choice === "track" ? known.tracks : [];
}

function runOf(choice: Choice, picked: Target | undefined, level: number): Run | null {
  if (choice === "stop") return { kind: "stop" };
  if (choice === "on" || choice === "off") return { kind: "power", on: choice === "on" };
  if (choice === "brightness") return Number.isInteger(level) && level >= 1 && level <= 100 ? { kind: "brightness", level } : null;
  if (picked === undefined) return null;
  if (choice === "basic_scene") return { kind: "basic_scene", scene: picked.id };
  if (choice === "track") return { kind: "track", track: picked.id, repeat: false };
  return picked.track === null ? { kind: "stage_scene", scene: picked.id } : { kind: "stage_scene", track: picked.track, scene: picked.id };
}

export function addForm(known: Targets, shown: (next: Remote) => void): HTMLElement {
  const form = element("form", "remote-add");
  const kind = element("select", "");
  kind.setAttribute("aria-label", t("remote.kind"));
  for (const choice of CHOICES) kind.add(new Option(t(KINDS[choice]), choice));
  const target = element("select", "");
  target.setAttribute("aria-label", t("remote.target"));
  const level = element("input", "remote-level");
  level.type = "number";
  level.min = "1";
  level.max = "100";
  level.value = "50";
  level.setAttribute("aria-label", t("remote.level"));
  const add = button(t("remote.add"), { small: true, primary: true, before: PLUS });
  add.type = "submit";
  const choice = (): Choice => (isChoice(kind.value) ? kind.value : "stop");
  const picked = (): Target | undefined => listOf(choice(), known).find((item) => keyOf(item) === target.value);
  const refresh = (): void => {
    const list = listOf(choice(), known);
    target.replaceChildren(...list.map((item) => new Option(item.name, keyOf(item))));
    target.hidden = list.length === 0;
    level.hidden = choice() !== "brightness";
    add.disabled = runOf(choice(), picked(), Number(level.value)) === null;
  };
  kind.addEventListener("change", refresh);
  level.addEventListener("input", refresh);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const run = runOf(choice(), picked(), Number(level.value));
    if (run === null) return;
    const action: NewAction = { run, single: true, pause: 0 };
    add.disabled = true;
    addAction(action)
      .then(shown)
      .catch((failure: unknown) => {
        faultToast(failure);
        add.disabled = false;
      });
  });
  form.append(kind, target, level, add);
  refresh();
  return form;
}
