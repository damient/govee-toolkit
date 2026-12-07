export function element<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, text = ""): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = text;
  return node;
}

/** The target of `event` takes text: Space and the other keys keep their meaning there. */
export const typing = (event: Event): boolean =>
  event.target instanceof Element &&
  event.target.closest(
    'input:not([type="range"], [type="checkbox"], [type="radio"], [type="button"], [type="submit"], [type="color"]), select, textarea, [contenteditable]',
  ) !== null;
