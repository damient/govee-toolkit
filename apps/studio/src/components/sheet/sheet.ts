import "./sheet.css";
import { t } from "../../core/i18n.ts";
import { BACK, CLOSE, icon } from "../icon/icon.ts";


export interface SheetOptions {
  /** The content of the head. */
  head: Node[];
  /** The controls on the right of the head. */
  end?: Node[];
  /** The name of the dialog for a screen reader. */
  label: string;
  /** Runs once, after the panel closes. */
  closed?: () => void;
  /**
   * `false` opens a drawer: the page stays in view, a close button sits in the head, a click outside closes it, and a
   * second drawer replaces the first. Default `true`.
   */
  modal?: boolean;
}

export interface Sheet {
  /** The content under the head. It scrolls. */
  body: HTMLElement;
  /** The row at the bottom. It does not scroll. */
  foot: HTMLElement;
  close(): void;
}

/** A modal dialog shows, on top of any drawer. */
const over = (): boolean => document.querySelector("dialog:modal") !== null;

/** The drawer that shows, if any. */
let drawer: (() => void) | null = null;

/** A button of the head that closes a drawer. */
function closer(close: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "icon-button sheet-close";
  button.setAttribute("aria-label", t("sheet.close"));
  button.append(icon(CLOSE));
  button.addEventListener("click", close);
  return button;
}

interface Frame {
  dialog: HTMLDialogElement;
  body: HTMLElement;
  foot: HTMLElement;
}

/** The dialog, its head, its body and its foot. Both buttons of the head call `close`. */
function frame(options: SheetOptions, modal: boolean, close: () => void): Frame {
  const dialog = document.createElement("dialog");
  dialog.className = modal ? "sheet" : "sheet drawer";
  dialog.setAttribute("aria-label", options.label);
  const head = document.createElement("header");
  head.className = "sheet-head";
  const shut = document.createElement("button");
  shut.type = "button";
  shut.className = "icon-button sheet-back";
  shut.setAttribute("aria-label", t("sheet.close"));
  shut.append(icon(BACK));
  shut.addEventListener("click", close);
  const end = document.createElement("div");
  end.className = "sheet-end";
  end.append(...(options.end ?? []));
  if (!modal) end.append(closer(close));
  head.append(shut, ...options.head, end);
  const body = document.createElement("div");
  body.className = "sheet-body";
  const foot = document.createElement("footer");
  foot.className = "sheet-foot";
  dialog.append(head, body, foot);
  return { dialog, body, foot };
}

/** The backdrop is the dialog itself, outside its box. */
function closeOnBackdrop(dialog: HTMLDialogElement, close: () => void): void {
  dialog.addEventListener("pointerdown", (event) => {
    if (event.target !== dialog) return;
    const box = dialog.getBoundingClientRect();
    const inside =
      event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
    if (!inside) close();
  });
}

/** Open a panel. Esc and the back button of a phone close it, and so does a click on the backdrop of a modal one. */
export function sheet(options: SheetOptions): Sheet {
  const modal = options.modal ?? true;
  let open = true;
  const close = (): void => {
    if (!open) return;
    open = false;
    if (drawer === close) drawer = null;
    document.removeEventListener("keydown", escape);
    document.removeEventListener("pointerdown", outside, true);
    dialog.close();
    dialog.remove();
    options.closed?.();
  };
  // A drawer gets no `cancel` event. A modal dialog on top of it takes Esc and the clicks first.
  const escape = (event: KeyboardEvent): void => {
    if (event.key === "Escape" && !event.defaultPrevented && !over()) close();
  };
  const outside = (event: Event): void => {
    if (event.target instanceof Node && !dialog.contains(event.target) && !over()) close();
  };
  const { dialog, body, foot } = frame(options, modal, close);
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  closeOnBackdrop(dialog, close);
  document.body.append(dialog);
  if (modal) dialog.showModal();
  else {
    drawer?.();
    drawer = close;
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside, true);
    dialog.show();
  }
  // The dialog takes the focus itself: the first control would show its ring and its tooltip.
  dialog.tabIndex = -1;
  dialog.focus();
  return { body, foot, close };
}
