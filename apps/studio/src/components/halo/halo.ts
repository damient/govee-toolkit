import "./halo.css";

// A touch screen has no hover, so the cards keep their plain border.
const hover = (): boolean => matchMedia("(hover: hover)").matches;

/**
 * The light under the pointer, on every card of `grid`: it spills onto the
 * neighbours. Give each card the `halo` class.
 */
export function halo(grid: HTMLElement): void {
  if (!hover()) return;
  const cards = [...grid.children].filter((card): card is HTMLElement => card instanceof HTMLElement);
  grid.addEventListener("pointermove", (event) => {
    // Read every box before the first write: a write between two reads forces
    // one style recalc per card.
    const boxes = cards.map((card) => card.getBoundingClientRect());
    cards.forEach((card, i) => {
      const box = boxes[i];
      if (box === undefined) return;
      card.style.setProperty("--mx", `${event.clientX - box.left}px`);
      card.style.setProperty("--my", `${event.clientY - box.top}px`);
    });
  });
  grid.addEventListener("pointerleave", () => {
    for (const card of cards) {
      card.style.removeProperty("--mx");
      card.style.removeProperty("--my");
    }
  });
}
