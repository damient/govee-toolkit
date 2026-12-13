import { empty } from "../../components/empty/empty.ts";
import { ARROW, icon } from "../../components/icon/icon.ts";
import { type Key, t } from "../../core/i18n.ts";
import { pathOf } from "../../core/router.ts";

const WAND =
  "M6 21L21 6l-3-3L3 18zM15 6l3 3M9 3a2 2 0 0 0 2 2 2 2 0 0 0-2 2 2 2 0 0 0-2-2 2 2 0 0 0 2-2M19 13a2 2 0 0 0 2 2 2 2 0 0 0-2 2 2 2 0 0 0-2-2 2 2 0 0 0 2-2";

/** The block of a page that needs lights, while the server knows none. `body` says what the lights give on that page. */
export function setupFirst(body: Key = "home.welcome.body"): HTMLElement {
  const start = document.createElement("a");
  start.className = "button primary";
  start.href = pathOf("setup");
  start.append(t("home.welcome.start"), icon(ARROW));
  return empty({ icon: WAND, title: t("home.welcome.title"), body: t(body), actions: [start] });
}
