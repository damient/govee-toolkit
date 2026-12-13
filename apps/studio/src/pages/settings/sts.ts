import { faultToast } from "../../components/toast/toast.ts";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";
import { setStats, statsOn } from "../../core/sts.ts";
import { CONTACT } from "../../core/version.ts";
import { switchButton } from "../../components/switch/switch.ts";
import { row } from "./row.ts";


/** The switch of the anonymous statistics. */
export function statsRow(): HTMLLIElement {
  const toggle = switchButton(false, t("settings.stats"));
  toggle.disabled = true;
  const show = (on: boolean): void => {
    toggle.setAttribute("aria-checked", String(on));
  };
  void statsOn().then(
    (on) => {
      show(on);
      toggle.disabled = false;
    },
    () => null,
  );
  toggle.addEventListener("click", () => {
    const next = toggle.getAttribute("aria-checked") !== "true";
    toggle.disabled = true;
    setStats(next).then(show, (failure: unknown) => {
        faultToast(failure);
      })
      .finally(() => {
        toggle.disabled = false;
      });
  });
  return row("settings.stats", toggle, "settings.stats.help");
}

/** Opens the mail app. The desktop app hands a `mailto:` link to the system. */
export function contactLine(): HTMLParagraphElement {
  const link = element("a", "", CONTACT);
  link.href = `mailto:${CONTACT}`;
  const line = element("p", "settings-contact", t("settings.contact"));
  line.append(link);
  return line;
}
