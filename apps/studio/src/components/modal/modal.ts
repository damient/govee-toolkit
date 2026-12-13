import "./modal.css";
import { icon } from "../icon/icon.ts";
import { t } from "../../core/i18n.ts";

export interface Action<T> {
  label: string;
  value: T;
  /** The action that the user came for: the colored button. */
  primary?: boolean;
}

export interface Modal<T> {
  /** A path of `icon.ts`, drawn large above a centered title. */
  icon?: string;
  title: string;
  body?: string;
  /** A form or a list under the body. The caller reads its state after the answer. */
  content?: HTMLElement;
  /** Checked on each change in `content`: the primary actions stay disabled while it answers `false`. */
  ready?: () => boolean;
  /** The first action is the answer to Esc. */
  actions: readonly [Action<T>, ...Action<T>[]];
  /** A click outside the modal answers as Esc. Keep it off where a stray click loses an input. */
  outside?: boolean;
}

/** The order on the screen: the primary actions come last. The order of `actions` still gives the answer to Esc. */
export function onScreen<T>(actions: readonly Action<T>[]): Action<T>[] {
  return [...actions.filter((action) => action.primary !== true), ...actions.filter((action) => action.primary === true)];
}

function mark(path: string): HTMLElement {
  const node = document.createElement("span");
  node.className = "modal-icon";
  node.append(icon(path));
  return node;
}

function frame<T>(modal: Modal<T>): [HTMLDialogElement, HTMLElement] {
  const dialog = document.createElement("dialog");
  dialog.className = "modal";
  const title = document.createElement("h2");
  title.id = "modal-title";
  title.textContent = modal.title;
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  dialog.setAttribute("aria-labelledby", title.id);
  if (modal.icon !== undefined) {
    dialog.classList.add("centered");
    dialog.append(mark(modal.icon));
  }
  dialog.append(title);
  if (modal.body !== undefined) {
    const body = document.createElement("p");
    body.textContent = modal.body;
    dialog.append(body);
  }
  if (modal.content) dialog.append(modal.content);
  dialog.append(buttons);
  return [dialog, buttons];
}

export function ask<T>(modal: Modal<T>): Promise<T> {
  const [dialog, buttons] = frame(modal);

  return new Promise((resolve) => {
    const close = (value: T): void => {
      dialog.close();
      dialog.remove();
      resolve(value);
    };
    for (const action of onScreen(modal.actions)) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = action.primary === true ? "button primary" : "button";
      button.textContent = action.label;
      button.addEventListener("click", () => {
        close(action.value);
      });
      // With no field, `showModal` focuses the first button: Enter must answer as Esc does.
      if (!modal.content && action === modal.actions[0]) button.autofocus = true;
      buttons.append(button);
    }
    const primaries = [...buttons.querySelectorAll<HTMLButtonElement>(".primary")];
    const check = (): void => {
      const ready = modal.ready?.() ?? true;
      for (const button of primaries) button.disabled = !ready;
    };
    // A text field fires `change` only on blur: `input` keeps the button in step with each key.
    modal.content?.addEventListener("input", check);
    modal.content?.addEventListener("change", check);
    check();
    if (modal.outside === true) {
      // A click on the backdrop targets the dialog: the box of the dialog tells it from a click on its padding.
      dialog.addEventListener("click", (event) => {
        const box = dialog.getBoundingClientRect();
        const inside = event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
        if (event.target === dialog && !inside) close(modal.actions[0].value);
      });
    }
    dialog.addEventListener("cancel", (event) => {
      event.preventDefault();
      close(modal.actions[0].value);
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}

/** The question before a leave with changes that are not saved. `body` names what is lost. Answers `true` to leave. */
export function confirmLeave(body: string): Promise<boolean> {
  return ask({
    title: t("modal.leave.title"),
    body,
    outside: true,
    actions: [
      { label: t("modal.leave.stay"), value: false, primary: true },
      { label: t("modal.leave.go"), value: true },
    ],
  });
}
