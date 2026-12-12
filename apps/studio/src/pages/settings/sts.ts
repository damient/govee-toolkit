import { help } from "../../components/help/help.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { element } from "../../core/dom.ts";
import { Failure, request, send } from "../../core/http.ts";
import { type Key, t } from "../../core/i18n.ts";
import { statsState } from "../../core/sts.ts";

const CONTACT = "contact@gvetk.com";

function isOn(body: unknown): boolean {
  if (typeof body !== "object" || body === null || !("on" in body) || typeof body.on !== "boolean") throw new Failure("unreadable");
  return body.on;
}

function title(text: Key, hint?: Key): HTMLSpanElement {
  const node = element("span", "grow", t(text));
  if (hint) node.append(" ", help(t(hint)));
  return node;
}

/** The switch of the anonymous statistics. Only the computer of the server can change it. */
export function statsRow(local: Promise<boolean>): HTMLLIElement {
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-label", t("settings.stats"));
  toggle.disabled = true;
  const show = (on: boolean): void => {
    toggle.setAttribute("aria-checked", String(on));
  };
  show(false);
  void Promise.all([request("/api/sts").then(isOn), local]).then(
    ([on, here]) => {
      show(on);
      toggle.disabled = !here;
    },
    () => null,
  );
  toggle.addEventListener("click", () => {
    const next = toggle.getAttribute("aria-checked") !== "true";
    toggle.disabled = true;
    send("/api/sts", "PUT", JSON.stringify({ on: next }))
      .then((body) => {
        statsState(body);
        return isOn(body);
      })
      .then(show, (failure: unknown) => {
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
