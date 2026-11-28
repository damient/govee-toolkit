// A touch screen has no hover, so the elements keep their neutral ring.
const hover = (): boolean => matchMedia("(hover: hover)").matches;

const move = (element: HTMLElement, event: PointerEvent, box: DOMRect): void => {
  element.style.setProperty("--mx", `${event.clientX - box.left}px`);
  element.style.setProperty("--my", `${event.clientY - box.top}px`);
};

const clear = (element: HTMLElement): void => {
  element.style.removeProperty("--mx");
  element.style.removeProperty("--my");
};

/** The light of one card spills onto its neighbours. */
export function halo(grid: HTMLElement): void {
  if (!hover()) return;
  const cards = [...grid.children].filter((card): card is HTMLElement => card instanceof HTMLElement);
  grid.addEventListener("pointermove", (event) => {
    // Read every box before the first write: a write between two reads forces
    // one style recalc per card.
    const boxes = cards.map((card) => card.getBoundingClientRect());
    cards.forEach((card, i) => {
      const box = boxes[i];
      if (box) move(card, event, box);
    });
  });
  grid.addEventListener("pointerleave", () => {
    for (const card of cards) clear(card);
  });
}

export function glow(button: HTMLElement): void {
  if (!hover()) return;
  button.addEventListener("pointermove", (event) => {
    move(button, event, button.getBoundingClientRect());
  });
  button.addEventListener("pointerleave", () => {
    clear(button);
  });
}
