// The window of the trace: it opens over the layout, and writes the shape that the user keeps.

import { Trace } from "./trace.ts";
import { lightOff } from "./api.ts";
import { cameraPicker } from "./camera.ts";
import { keep } from "./keep.ts";
import { tool } from "../keys.ts";
import { select } from "../model.ts";
import { ask } from "../../../../components/modal/modal.ts";
import { element } from "../../../../core/dom.ts";
import { t } from "../../../../core/i18n.ts";

/** A reload or a closed tab ends the page with the window open: the light goes back all the same. */
const leave = (): void => void lightOff(true);

/** Opens the trace of light `id`. The light shows its rainbow on the photo step. */
export async function openTrace(id: string): Promise<void> {
  let trace: Trace | null = null;
  const camera = cameraPicker(() => {
    trace?.again();
  });
  if (!camera) {
    await ask({ title: t("stage.trace.title"), content: element("p", "", t("stage.trace.nocamera")), actions: [{ label: t("modal.close"), value: false, primary: true }] });
    return;
  }
  const made = new Trace(id, camera);
  trace = made;
  const answer = ask({
    title: t("stage.trace.title"),
    content: made.content,
    ready: () => made.shape() !== null,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("stage.trace.save"), value: true, primary: true },
    ],
  });
  const dialog = made.content.closest("dialog");
  dialog?.classList.add("trace-modal");
  const buttons = dialog?.querySelector<HTMLElement>(".buttons");
  if (buttons) made.footer(buttons);
  const title = dialog?.querySelector("h2");
  if (title) {
    const top = element("div", "trace-top");
    title.replaceWith(top);
    top.append(title, made.tabs);
  }
  addEventListener("pagehide", leave);
  void made.glow();
  const kept = await answer;
  removeEventListener("pagehide", leave);
  made.close();
  const traced = kept ? made.shape() : null;
  if (!traced) return;
  keep(id, traced.path, traced.along);
  // The light is in place: the panel shows it, and a click in the view places nothing more.
  tool("select");
  select({ kind: "light", id });
}
