// The bar sits over the beam, so it starts bare: no ground and no line.

// How far the reader must scroll, in pixels.
const DEPTH = 70;

export function topbar(el: HTMLElement): void {
  if (!document.querySelector(".aurora")) return;

  // `scrollY` is read straight in the handler: it costs no layout, and a
  // frame in flight would leave the bar wrong while frames are throttled.
  const read = () => {
    el.toggleAttribute("data-past-top", scrollY > DEPTH);
  };
  addEventListener("scroll", read, { passive: true });
  read();
}
