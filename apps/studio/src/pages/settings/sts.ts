import { help } from "../../components/help/help.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { element } from "../../core/dom.ts";
import { type Key, t } from "../../core/i18n.ts";
import { setStats, statsOn } from "../../core/sts.ts";
import { CONTACT } from "../../core/version.ts";
import { switchButton } from "../../components/switch/switch.ts";

function title(text: Key, hint?: Key): HTMLSpanElement {
  const node = element("span", "grow", t(text));
  if (hint) node.append(" ", help(t(hint)));
  return node;
}

/** The switch of the anonymous statistics. Only the computer of the server can change it. */
export function statsRow(local: Promise<boolean>): HTMLLIElement {
  const toggle = switchButton(false, t("settings.stats"));
  toggle.disabled = true;
  const show = (on: boolean): void => {
    toggle.setAttribute("aria-checked", String(on));
  };
  void Promise.all([statsOn(), local]).then(
    ([on, here]) => {
      show(on);
      toggle.disabled = !here;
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
  const li = document.createElement("li");
  li.append(title("settings.stats", "settings.stats.help"), toggle);
  return li;
}

/** Opens the mail app. The desktop app hands a `mailto:` link to the system. */
export function contactLine(): HTMLParagraphElement {
  const link = element("a", "", CONTACT);
  link.href = `mailto:${CONTACT}`;
  const line = element("p", "settings-contact", t("settings.contact"));
  line.append(link);
  return line;
}
