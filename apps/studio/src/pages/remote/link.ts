// The link to the relay: the switch, the studio ID, the key and the state of the link.

import { type Key, t } from "../../core/i18n.ts";
import { type LinkChange, type LinkState, type LinkStatus, type Remote, saveLink } from "../../core/remote.ts";
import { type Alert, alert } from "../../components/alert/alert.ts";
import { button } from "../../components/button/button.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { element } from "../../core/dom.ts";

const TONES: Record<LinkState, Alert["tone"]> = {
  off: "info",
  connecting: "info",
  online: "success",
  offline: "warning",
  refused: "error",
  replaced: "error",
  rejected: "error",
};

const STATUS: Record<LinkState, Key> = {
  off: "remote.status.off",
  connecting: "remote.status.connecting",
  online: "remote.status.online",
  offline: "remote.status.offline",
  refused: "remote.status.refused",
  replaced: "remote.status.replaced",
  rejected: "remote.status.rejected",
};

export function statusLine(status: LinkStatus): HTMLElement {
  const failure = status.error === null ? undefined : new Error(status.error);
  return alert({ tone: TONES[status.state], title: t(STATUS[status.state]), failure });
}

function row(name: Key, control: HTMLElement): HTMLLIElement {
  const li = element("li", "");
  const label = element("label", "grow", t(name));
  if (control.id !== "") label.htmlFor = control.id;
  li.append(label, control);
  return li;
}

function field(id: string, type: string): HTMLInputElement {
  const input = element("input", "remote-field");
  input.id = id;
  input.type = type;
  input.autocomplete = "off";
  input.spellcheck = false;
  return input;
}

/** `shown` runs with the state that the server answers after a save. */
export function linkCard(state: Remote, shown: (next: Remote) => void): HTMLElement {
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.id = "remote-enabled";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-checked", String(state.enabled));
  const studio = field("remote-studio", "text");
  studio.value = state.studioId ?? "";
  studio.placeholder = "st_";
  const key = field("remote-key", "password");
  key.placeholder = state.keySaved ? t("remote.key.saved", { end: state.keyEnd ?? "" }) : "sk_";
  const save = button(t("remote.save"), { small: true, primary: true });
  const send = (change: LinkChange, done: Key | null): void => {
    save.disabled = true;
    toggle.disabled = true;
    saveLink(change)
      .then((next) => {
        if (done !== null) toast({ tone: "success", title: t(done) });
        shown(next);
      })
      .catch((failure: unknown) => {
        faultToast(failure);
        save.disabled = false;
        toggle.disabled = false;
      });
  };
  toggle.addEventListener("click", () => {
    send({ enabled: toggle.getAttribute("aria-checked") !== "true" }, null);
  });
  save.addEventListener("click", () => {
    const change: LinkChange = { studio_id: studio.value.trim() || null };
    // An empty field keeps the saved key.
    if (key.value.trim() !== "") change.key = key.value.trim();
    send(change, "remote.saved");
  });
  const list = element("ul", "list");
  const actions = element("li", "remote-save");
  actions.append(save);
  list.append(row("remote.enabled", toggle), row("remote.studio_id", studio), row("remote.key", key), actions);
  return list;
}
