// The link to the relay: the switch, the studio ID, the key and the state of the link.

import { type Key, t } from "../../core/i18n.ts";
import { type LinkChange, type LinkState, type LinkStatus, type Remote, saveLink } from "../../core/remote.ts";
import { type Alert, alert } from "../../components/alert/alert.ts";
import { button, iconButton } from "../../components/button/button.ts";
import { EDIT } from "../../components/icon/icon.ts";
import { ask } from "../../components/modal/modal.ts";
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

interface Field {
  node: HTMLLabelElement;
  input: HTMLInputElement;
  /** `null` clears the message. */
  flag: (message: Key | null) => void;
}

function field(name: Key, type: string): Field {
  const node = element("label", "remote-field");
  const input = element("input", "remote-input");
  input.type = type;
  input.autocomplete = "off";
  input.spellcheck = false;
  const error = element("span", "remote-error");
  error.hidden = true;
  const flag = (message: Key | null): void => {
    error.hidden = message === null;
    error.textContent = message === null ? "" : t(message);
    input.setAttribute("aria-invalid", String(message !== null));
  };
  input.addEventListener("input", () => {
    flag(null);
  });
  node.append(element("span", "remote-label", t(name)), input, error);
  return { node, input, flag };
}

/** The shapes that the server accepts: `action.rs`. */
const STUDIO_ID = /^st_[a-z0-9]{16,64}$/u;
const KEY = /^sk_[a-z0-9]{32,128}$/u;

/** `required` is false when the server holds a key: an empty field keeps it. */
function problem(value: string, shape: RegExp, required: boolean, empty: Key, wrong: Key): Key | null {
  if (value === "") return required ? empty : null;
  return shape.test(value) ? null : wrong;
}

/** One line: the switch of the link, the studio ID, and `edit`, which opens the fields. */
function switchRow(state: Remote, edit: () => void): { head: HTMLElement; toggle: HTMLButtonElement } {
  const head = element("div", "remote-switch");
  const label = element("span", "remote-switch-label", t("remote.enabled"));
  label.id = "remote-enabled";
  const id = element("code", "remote-studio", state.studioId ?? "");
  const open = iconButton(EDIT, t("remote.edit"));
  open.addEventListener("click", edit);
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-checked", String(state.enabled));
  toggle.setAttribute("aria-labelledby", label.id);
  head.append(label, id, open, toggle);
  return { head, toggle };
}

function credentials(state: Remote): { studioField: Field; keyField: Field } {
  const studioField = field("remote.studio_id", "text");
  studioField.input.value = state.studioId ?? "";
  studioField.input.placeholder = "st_";
  const keyField = field("remote.key", "password");
  keyField.input.placeholder = state.keySaved ? t("remote.key.saved", { end: state.keyEnd ?? "" }) : "sk_";
  return { studioField, keyField };
}

/** `null` after it flags a field to correct. An empty key field keeps the saved key. */
function checked(state: Remote, studioField: Field, keyField: Field): LinkChange | null {
  const [studio, key] = [studioField.input.value.trim(), keyField.input.value.trim()];
  const idProblem = problem(studio, STUDIO_ID, true, "remote.studio_id.empty", "remote.studio_id.wrong");
  const keyProblem = problem(key, KEY, !state.keySaved, "remote.key.empty", "remote.key.wrong");
  studioField.flag(idProblem);
  keyField.flag(keyProblem);
  if (idProblem !== null || keyProblem !== null) return null;
  return key === "" ? { studio_id: studio } : { studio_id: studio, key };
}

interface Fields {
  fields: HTMLElement;
  studioField: Field;
  keyField: Field;
}

/** Reset removes the studio ID and the key after a question. Cancel closes the fields and drops the input. */
function editButtons(state: Remote, open: Fields, send: (change: LinkChange, done: Key | null) => void): HTMLElement[] {
  const reset = button(t("remote.reset"));
  reset.classList.add("remote-reset");
  reset.addEventListener("click", () => {
    ask({
      title: t("remote.reset.title"),
      body: t("remote.reset.body"),
      actions: [
        { label: t("modal.cancel"), value: false },
        { label: t("remote.reset"), value: true, primary: true },
      ],
    }).then(
      (yes) => {
        if (yes) send({ enabled: false, studio_id: null, key: null }, null);
      },
      (failure: unknown) => {
        faultToast(failure);
      },
    );
  });
  const cancel = button(t("modal.cancel"));
  cancel.addEventListener("click", () => {
    open.studioField.input.value = state.studioId ?? "";
    open.keyField.input.value = "";
    open.studioField.flag(null);
    open.keyField.flag(null);
    open.fields.hidden = true;
  });
  return [reset, cancel];
}

/**
 * `shown` runs with the state that the server answers after a save. Before the relay accepts the access, the
 * card has no switch, and its button connects at once. After, the card is one line, and its fields stay
 * closed until the user asks to change them.
 */
export function linkCard(state: Remote, shown: (next: Remote) => void): HTMLElement {
  const setup = !state.verified;
  const form = element("form", "remote-panel remote-link");
  const fields = element("div", "remote-fields");
  fields.hidden = !setup;
  const { head, toggle } = switchRow(state, () => {
    fields.toggleAttribute("hidden");
    studio.focus();
  });
  const { studioField, keyField } = credentials(state);
  const studio = studioField.input;
  const save = button(t(setup ? "remote.connect" : "remote.save"), { primary: true });
  save.type = "submit";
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
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const change = checked(state, studioField, keyField);
    if (change === null) return;
    if (setup) change.enabled = true;
    send(change, setup ? null : "remote.saved");
  });
  const foot = element("div", "remote-foot");
  if (!setup) foot.append(...editButtons(state, { fields, studioField, keyField }, send));
  foot.append(save);
  if (!setup) form.append(head);
  fields.append(studioField.node, keyField.node, foot);
  form.append(fields);
  return form;
}
