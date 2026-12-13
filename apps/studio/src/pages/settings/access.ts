import { type Access, access, setAccess } from "../../core/access.ts";
import { ask } from "../../components/modal/modal.ts";
import { button } from "../../components/button/button.ts";
import { codePair } from "../../components/code/pair.ts";
import { element } from "../../core/dom.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { LOCK } from "../../components/icon/icon.ts";
import { t } from "../../core/i18n.ts";

/** `undefined` when the user cancels. */
async function askCode(): Promise<string | undefined> {
  const pair = codePair();
  const form = element("form", "access-form");
  form.append(pair.node);
  form.addEventListener("input", () => {
    form.dispatchEvent(new Event("change"));
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
  });
  queueMicrotask(() => {
    pair.focus();
  });
  const yes = await ask({
    icon: LOCK,
    title: t("access.new"),
    body: t("access.help"),
    content: form,
    ready: () => pair.value() !== null,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("access.save"), value: true, primary: true },
    ],
  });
  return yes ? (pair.value() ?? undefined) : undefined;
}

/** The access code that a phone or a computer on the network gives once. */
export function accessRow(): HTMLLIElement {
  const state = element("span", "muted");
  const change = button(t("access.set"));
  const remove = button(t("access.remove"));
  const show = (now: Access): void => {
    state.textContent = t(now.set ? "access.on" : "access.off");
    change.textContent = t(now.set ? "access.change" : "access.set");
    remove.hidden = !now.set;
  };
  const run = (task: () => Promise<Access | undefined>, saved: string): void => {
    task().then(
      (now) => {
        if (now === undefined) return;
        show(now);
        toast({ tone: "success", title: saved });
      },
      (failure: unknown) => {
        faultToast(failure);
      },
    );
  };
  change.addEventListener("click", () => {
    run(async () => {
      const code = await askCode();
      return code === undefined ? undefined : setAccess(code);
    }, t("access.saved"));
  });
  remove.addEventListener("click", () => {
    run(() => setAccess(null), t("access.removed"));
  });
  remove.hidden = true;
  void access().then(show, () => {});
  const box = element("span", "wifi-control");
  const actions = element("span", "wifi-actions");
  actions.append(change, remove);
  box.append(state, actions);
  const name = element("span", "grow", t("settings.access"));
  name.append(" ", help(t("access.help")));
  const li = document.createElement("li");
  li.append(name, box);
  return li;
}
