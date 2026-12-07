// A modal dialog over the page. The dialog leaves the page on close, so a
// player in it stops.

const CLOSE_ICON = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>';

export interface Lightbox {
  dialog: HTMLDialogElement;
  /** The box that holds the content. */
  frame: HTMLElement;
}

/** Open a dialog with `label`, a close button with `close`, and `content` in the frame. `kind` is a class of the dialog. */
export function lightbox(label: string, close: string, content: HTMLElement, kind = ""): Lightbox {
  const dialog = document.createElement("dialog");
  dialog.className = kind === "" ? "lightbox" : `lightbox ${kind}`;
  dialog.setAttribute("aria-label", label);
  const button = document.createElement("button");
  button.type = "button";
  button.className = "lightbox-close";
  button.setAttribute("aria-label", close);
  button.innerHTML = CLOSE_ICON;
  const frame = document.createElement("div");
  frame.className = "lightbox-frame";
  frame.append(content);
  dialog.append(button, frame);
  const shut = () => {
    dialog.close();
    dialog.remove();
  };
  button.addEventListener("click", shut);
  // A click on the backdrop lands on the dialog itself.
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) shut();
  });
  // Escape closes the dialog without a click.
  dialog.addEventListener("close", () => {
    dialog.remove();
  });
  document.body.append(dialog);
  dialog.showModal();
  return { dialog, frame };
}
