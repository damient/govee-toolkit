import "./popover.css";
import { type Modal, onScreen } from "../modal/modal.ts";
import { element } from "../../core/dom.ts";

export interface Popover<T> extends Omit<Modal<T>, "icon" | "outside"> {
  anchor: HTMLElement;
  /** The answer to Esc, a press outside the bubble and `unpop`. The value of the first action by default. */
  dismissed?: T;
  /** The bubble goes in the flow right after `anchor`, with no arrow: in a list that `anchor` belongs to. */
  inline?: boolean;
}

const MARGIN = 8;
const GAP = 10;
/** From the arrow to the right edge of the bubble, when the screen leaves the room. */
const INSET = 36;

const shown = new WeakMap<HTMLElement, () => void>();

/** Under `anchor` when it fits there, above it when it does not. The arrow points at the middle of `anchor`. */
function place(anchor: HTMLElement, node: HTMLElement): void {
  const box = anchor.getBoundingClientRect();
  const width = node.offsetWidth;
  const height = node.offsetHeight;
  const middle = box.left + box.width / 2;
  const left = Math.max(MARGIN, Math.min(middle + INSET - width, innerWidth - width - MARGIN));
  const below = box.bottom + GAP;
  const above = below + height > innerHeight - MARGIN && box.top - GAP - height >= MARGIN;
  node.classList.toggle("above", above);
  node.style.left = `${left}px`;
  node.style.top = `${above ? box.top - GAP - height : below}px`;
  node.style.setProperty("--arrow", `${middle - left}px`);
}

function frame<T>(spec: Popover<T>): [HTMLElement, HTMLElement] {
  const node = element("div", "");
  node.setAttribute("role", "dialog");
  const title = element("h2", "", spec.title);
  title.id = "popover-title";
  node.setAttribute("aria-labelledby", title.id);
  node.append(title);
  if (spec.body !== undefined) node.append(element("p", "", spec.body));
  if (spec.content) node.append(spec.content);
  const buttons = element("div", "buttons");
  node.append(buttons);
  return [node, buttons];
}

/** Close the bubble at `anchor` with its `dismissed` answer. Answers `false` when `anchor` shows no bubble. */
export function unpop(anchor: HTMLElement): boolean {
  const close = shown.get(anchor);
  close?.();
  return close !== undefined;
}

function fill<T>(spec: Popover<T>, buttons: HTMLElement, close: (value: T) => void): void {
  for (const action of onScreen(spec.actions)) {
    const button = element("button", action.primary === true ? "button primary" : "button", action.label);
    button.type = "button";
    button.addEventListener("click", () => {
      close(action.value);
    });
    buttons.append(button);
  }
  const primaries = [...buttons.querySelectorAll<HTMLButtonElement>(".primary")];
  const check = (): void => {
    const ready = spec.ready?.() ?? true;
    for (const button of primaries) button.disabled = !ready;
  };
  spec.content?.addEventListener("change", check);
  check();
}

function listen(on: boolean, watch: (event: Event) => void, follow: () => void): void {
  const onPage = on ? document.addEventListener.bind(document) : document.removeEventListener.bind(document);
  const onWindow = on ? addEventListener : removeEventListener;
  onPage("pointerdown", watch, true);
  onPage("keydown", watch, true);
  onPage("scroll", follow, true);
  onWindow("resize", follow);
}

export interface Bubble {
  anchor: HTMLElement;
  /** Gets the class `popover`. */
  node: HTMLElement;
  /** The bubble goes in the flow right after `anchor`, with no arrow: in a list that `anchor` belongs to. */
  inline?: boolean;
  /** Runs on Esc, a press outside the bubble and `unpop`. It must close the bubble. The default closes it. */
  dismissed?: () => void;
}

/**
 * Show `node` at `anchor`, and answer the function that closes it. A bubble that `anchor` shows closes first.
 * A press on `anchor` does not close the bubble: its handler calls `unpop`.
 */
export function bubble(spec: Bubble): () => void {
  const { anchor, node } = spec;
  const inline = spec.inline === true;
  unpop(anchor);
  // In the dialog of `anchor`: a modal dialog makes the rest of the page inert, and a drawer closes on a press outside it.
  const host = anchor.closest("dialog") ?? document.body;
  node.classList.add("popover");
  node.classList.toggle("inline", inline);
  const follow = (): void => {
    if (!inline) place(anchor, node);
  };
  const watch = (event: Event): void => {
    if (event instanceof KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
    } else if (event.target instanceof Node && (node.contains(event.target) || anchor.contains(event.target))) return;
    dismiss();
  };
  const close = (): void => {
    listen(false, watch, follow);
    shown.delete(anchor);
    anchor.setAttribute("aria-expanded", "false");
    node.remove();
  };
  const dismiss = spec.dismissed ?? close;
  listen(true, watch, follow);
  shown.set(anchor, dismiss);
  anchor.setAttribute("aria-expanded", "true");
  if (inline) anchor.after(node);
  else host.append(node);
  follow();
  return close;
}

/** A bubble with a title and actions. It answers the value of the action. */
export function pop<T>(spec: Popover<T>): Promise<T> {
  const cancel = spec.dismissed ?? spec.actions[0].value;
  const [node, buttons] = frame(spec);
  return new Promise((resolve) => {
    let shut: (() => void) | null = null;
    const close = (value: T): void => {
      shut?.();
      resolve(value);
    };
    fill(spec, buttons, close);
    shut = bubble({ anchor: spec.anchor, node, inline: spec.inline === true, dismissed: () => { close(cancel); } });
    node.querySelector<HTMLElement>("[autofocus]")?.focus();
  });
}
