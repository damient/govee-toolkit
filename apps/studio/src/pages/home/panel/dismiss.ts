/**
 * A press outside `field` and Esc call `close` while `open` holds. Esc then leaves the panel open. The listeners go
 * once `field` leaves the page.
 */
export function dismiss(field: HTMLElement, open: () => boolean, close: () => void): void {
  const watch = (event: Event): void => {
    if (!field.isConnected) {
      document.removeEventListener("pointerdown", watch, true);
      document.removeEventListener("keydown", watch, true);
      return;
    }
    if (!open()) return;
    if (event instanceof KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
    } else if (event.target instanceof Node && field.contains(event.target)) return;
    close();
  };
  document.addEventListener("pointerdown", watch, true);
  document.addEventListener("keydown", watch, true);
}
