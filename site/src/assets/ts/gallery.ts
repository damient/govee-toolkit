// Without this script, a gallery link opens its image as a page.

import { lightbox } from "./lightbox.ts";
import { say } from "./strings.ts";

const ARROW = (path: string) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path}"/></svg>`;

interface Shot {
  src: string;
  alt: string;
}

function arrow(label: string, path: string, kind: string, move: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = `lightbox-step ${kind}`;
  button.setAttribute("aria-label", label);
  button.innerHTML = ARROW(path);
  button.addEventListener("click", move);
  // A quick second click would select the image beside the button.
  button.addEventListener("mousedown", (event) => {
    event.preventDefault();
  });
  return button;
}

function show(shots: Shot[], first: number): void {
  let at = first;
  const image = document.createElement("img");
  const { dialog, frame } = lightbox(say("shot"), say("shot_close"), image, "pictures");
  const draw = () => {
    const shot = shots[at];
    if (shot === undefined) return;
    image.src = shot.src;
    image.alt = shot.alt;
  };
  const step = (by: number) => () => {
    at = (at + by + shots.length) % shots.length;
    draw();
  };
  if (shots.length > 1) {
    frame.append(arrow(say("shot_prev"), "M15 6l-6 6 6 6", "prev", step(-1)), arrow(say("shot_next"), "M9 6l6 6-6 6", "next", step(1)));
    dialog.addEventListener("keydown", (event) => {
      if (event.key === "ArrowLeft") step(-1)();
      else if (event.key === "ArrowRight") step(1)();
    });
  }
  draw();
}

/** The image of the theme of the page: `data-light` holds the light one. */
function source(link: HTMLAnchorElement): string {
  const light = link.dataset.light;
  return document.documentElement.dataset.theme === "light" && light !== undefined && light !== "" ? new URL(light, location.href).href : link.href;
}

export function gallery(root: HTMLElement): void {
  const links = [...root.querySelectorAll<HTMLAnchorElement>("a[data-shot]")];
  for (const link of links) {
    link.addEventListener("click", (event) => {
      event.preventDefault();
      // The large image and its thumbnail open the same file: the lightbox shows it once.
      const shots: Shot[] = [];
      for (const other of links) {
        const src = source(other);
        if (!shots.some((shot) => shot.src === src)) shots.push({ src, alt: other.querySelector("img")?.alt ?? "" });
      }
      show(shots, shots.findIndex((shot) => shot.src === source(link)));
    });
  }
}
