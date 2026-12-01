import { type Stage, saveStage } from "../../../core/stage.ts";
import { faultToast, toast } from "../../../components/toast/toast.ts";
import { ask } from "../../../components/modal/modal.ts";
import { current } from "./model.ts";
import { element } from "../../../core/dom.ts";
import { guard } from "../../../core/router.ts";
import { t } from "../../../core/i18n.ts";

export interface Saver {
  button: HTMLButtonElement;
  /** Call after each change of the layout. */
  changed: () => void;
}

function confirmLeave(): Promise<boolean> {
  return ask({
    title: t("stage.leave.title"),
    body: t("stage.leave.body"),
    actions: [
      { label: t("stage.leave.stay"), value: false },
      { label: t("stage.leave.go"), value: true, primary: true },
    ],
  });
}

/** The Save button of the layout. A change stays on the page until a click on it, and a leave asks first. */
export function saver(signal: AbortSignal, saved: (stage: Stage) => void): Saver {
  let change = 0;
  let stored = 0;
  const button = element("button", "button primary", t("stage.save"));
  button.type = "button";
  button.disabled = true;
  const dirty = (): boolean => change !== stored;
  const update = (): void => {
    button.disabled = !dirty();
  };
  button.addEventListener("click", () => {
    const at = change;
    const stage = structuredClone(current());
    button.disabled = true;
    saveStage(stage)
      .then(() => {
        stored = at;
        saved(stage);
        toast({ tone: "success", title: t("stage.saved") });
      })
      .catch((error: unknown) => {
        faultToast(error, t("stage.save.failed"));
      })
      .finally(update);
  });
  guard(() => (dirty() ? confirmLeave() : Promise.resolve(true)), signal);
  addEventListener(
    "beforeunload",
    (event) => {
      if (dirty()) event.preventDefault();
    },
    { signal },
  );
  return {
    button,
    changed: () => {
      change += 1;
      update();
    },
  };
}
