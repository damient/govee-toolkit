import "./menu.css";
import { icon } from "../icon/icon.ts";
import { element } from "../../core/dom.ts";

const DOTS = "M12 5h.01M12 12h.01M12 19h.01";

export interface MenuItem {
  text: string;
  icon: string;
  run: () => void;
  /** `danger` marks an action that deletes. */
  tone?: "plain" | "danger";
  /** Makes the item a check box. The menu reads it each time it opens, and shows `icon` only when it is `true`. */
  checked?: () => boolean;
  /** An icon at the right end of the item, for a state. */
  trailing?: string;
}

export interface Menu {
  label: string;
  items: MenuItem[];
  /** The list opens above the button when it fits there, and below when it does not. */
  above?: boolean;
  /** The icon of the button. The default is three dots. */
  icon?: string;
  round?: boolean;
}

function place(button: HTMLElement, list: HTMLElement, above: boolean): void {
  const margin = 6;
  const box = button.getBoundingClientRect();
  const left = Math.max(margin, Math.min(box.right - list.offsetWidth, innerWidth - list.offsetWidth - margin));
  const below = box.bottom + margin;
  const over = box.top - margin - list.offsetHeight;
  const fitsBelow = below + list.offsetHeight <= innerHeight - margin;
  const top = (above && over >= margin) || !fitsBelow ? over : below;
  list.style.left = `${left}px`;
  list.style.top = `${top}px`;
}

function mark(node: HTMLElement, item: MenuItem): void {
  if (!item.checked) return;
  const on = item.checked();
  node.setAttribute("aria-checked", String(on));
  node.replaceChildren(icon(on ? item.icon : ""), item.text);
}

function marks(nodes: HTMLElement[], items: MenuItem[]): void {
  for (const [i, node] of nodes.entries()) {
    const item = items[i];
    if (item) mark(node, item);
  }
}

function entry(item: MenuItem, close: () => void): HTMLButtonElement {
  const node = element("button", `menu-item ${item.tone ?? "plain"}`);
  node.type = "button";
  node.setAttribute("role", item.checked ? "menuitemcheckbox" : "menuitem");
  node.tabIndex = -1;
  node.append(icon(item.icon), item.text);
  if (item.trailing !== undefined) {
    const end = icon(item.trailing);
    end.classList.add("menu-trailing");
    node.append(end);
  }
  node.addEventListener("click", () => {
    close();
    item.run();
  });
  return node;
}

/** A popover in the top layer: a card with `overflow: hidden` clips a fixed list in WebKit. */
function popup(): HTMLElement {
  const list = element("div", "menu-list");
  list.setAttribute("role", "menu");
  list.popover = "manual";
  return list;
}

function toggle(list: HTMLElement, open: boolean): void {
  if (open) list.showPopover();
  else if (list.matches(":popover-open")) list.hidePopover();
}

/** Arrow keys move in the list. Esc, a click elsewhere and a scroll close it. */
export function menu(spec: Menu): HTMLElement {
  const wrap = element("span", "menu");
  const button = element("button", spec.round === true ? "icon-button round menu-button" : "icon-button menu-button");
  button.type = "button";
  button.setAttribute("aria-label", spec.label);
  button.setAttribute("aria-haspopup", "menu");
  button.setAttribute("aria-expanded", "false");
  button.append(icon(spec.icon ?? DOTS));
  const list = popup();
  const items = (): HTMLElement[] => [...list.querySelectorAll<HTMLElement>(".menu-item")];
  const outside = (event: Event): void => {
    if (event.target instanceof Node && wrap.contains(event.target)) return;
    show(false);
  };
  let opened = false;
  function show(open: boolean): void {
    opened = open;
    toggle(list, open);
    button.setAttribute("aria-expanded", String(open));
    const listen = open ? document.addEventListener.bind(document) : document.removeEventListener.bind(document);
    listen("pointerdown", outside, true);
    listen("scroll", outside, true);
    if (open) marks(items(), spec.items);
    if (open) place(button, list, spec.above === true);
  }
  list.append(...spec.items.map((item) => entry(item, () => {
    show(false);
  })));
  button.addEventListener("click", () => {
    show(!opened);
    if (opened) items()[0]?.focus();
  });
  wrap.addEventListener("keydown", (event) => {
    if (!opened) return;
    const all = items();
    const at = all.findIndex((node) => node === document.activeElement);
    if (event.key === "Escape") {
      show(false);
      button.focus();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : all.length - 1;
      all[(at + step) % all.length]?.focus();
    }
  });
  wrap.append(button, list);
  return wrap;
}
