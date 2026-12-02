import { type Stage, saveStage } from "../../../core/stage.ts";
import { faultToast, toast } from "../../../components/toast/toast.ts";
import { ask } from "../../../components/modal/modal.ts";
import { current } from "./model.ts";
import { button as textButton } from "../../../components/button/button.ts";
import { guard } from "../../../core/router.ts";
import { t } from "../../../core/i18n.ts";

export interface Saver {
  button: HTMLButtonElement;
  /** Call after each change of the layout. */
  changed: () => void;
}

/** Ask before the page goes with changes that are not saved. */
export function confirmLeave(body = t("stage.leave.body")): Promise<boolean> {
  return ask({
    title: t("stage.leave.title"),
    body,
    actions: [
      { label: t("stage.leave.stay"), value: false },
      { label: t("stage.leave.go"), value: true, primary: true },
    ],
  });
}

/** The Save button of the layout, also on Cmd or Ctrl and S. A change stays on the page until a save, and a leave asks first. */
export function saver(signal: AbortSignal, saved: (stage: Stage) => void): Saver {
  let change = 0;
  let stored = 0;
  const button = textButton(t("stage.save"), { primary: true, small: true });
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
  addEventListener(
    "keydown",
    (event) => {
      if (!(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== "s") return;
      event.preventDefault();
      if (!button.disabled) button.click();
    },
    { signal },
  );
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
