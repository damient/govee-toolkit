// While DreamView holds the lights: a cover over the views that send to them, and the toast of a refused change.

import "./dreamview.css";
import { PAGE_ICONS } from "../components/icon/pages.ts";
import { STOP } from "../components/icon/icon.ts";
import { button } from "../components/button/button.ts";
import { faultToast, onBusy, toast } from "../components/toast/toast.ts";
import { follow, stopDreamview, watchDreamview } from "../core/dreamview-live.ts";
import { notice } from "../components/notice/notice.ts";
import { pathOf } from "../core/router.ts";
import { t } from "../core/i18n.ts";

/** Stop DreamView. `done` runs after the answer, also after a failure. */
function stopButton(done: () => void = () => {}): HTMLButtonElement {
  const node = button(t("dreamview.stop"), { primary: true, before: STOP });
  node.addEventListener("click", () => {
    node.disabled = true;
    stopDreamview().then(
      () => {
        node.disabled = false;
        done();
      },
      (failure: unknown) => {
        node.disabled = false;
        faultToast(failure, t("dreamview.stop.failed"));
        done();
      },
    );
  });
  return node;
}

function openLink(): HTMLAnchorElement {
  const link = document.createElement("a");
  link.className = "button";
  link.href = pathOf("dreamview");
  link.textContent = t("dreamview.open");
  return link;
}

function cover(): HTMLElement {
  const box = document.createElement("div");
  box.className = "dreamview-cover";
  box.append(
    notice({
      icon: PAGE_ICONS.dreamview.d,
      title: t("dreamview.busy.title"),
      body: t("dreamview.busy.body"),
      tone: "ember",
      actions: [stopButton(), openLink()],
    }),
  );
  return box;
}

function busyToast(): () => void {
  let close: (() => void) | null = null;
  close = toast({
    tone: "warning",
    title: t("dreamview.busy.title"),
    body: t("dreamview.busy.body"),
    actions: [
      stopButton(() => {
        close?.();
      }),
    ],
  });
  return close;
}

/** Follow the state of DreamView in `app`. Call the function that it returns after a change of language. */
export function dreamviewShell(app: HTMLElement): () => void {
  let shown = cover();
  app.append(shown);
  onBusy(busyToast);
  follow((status) => {
    app.dataset["dreamview"] = status.state === "on" || status.state === "starting" ? "on" : "off";
  });
  watchDreamview();
  return () => {
    const next = cover();
    shown.replaceWith(next);
    shown = next;
  };
}
