// The player loads on the first click only. Before that the page shows the
// thumbnail, and no request goes to the video host.

import { lightbox } from "./lightbox.ts";
import { say } from "./strings.ts";

const LIGHTBOX = "(min-width: 768px)";

function player(id: string): HTMLIFrameElement {
  const frame = document.createElement("iframe");
  frame.src = `https://www.youtube-nocookie.com/embed/${encodeURIComponent(id)}?autoplay=1&playsinline=1&rel=0`;
  frame.title = "Govee Toolkit demo";
  frame.allow = "autoplay; encrypted-media; picture-in-picture; fullscreen";
  frame.referrerPolicy = "strict-origin-when-cross-origin";
  frame.allowFullscreen = true;
  return frame;
}

function inline(link: HTMLAnchorElement, id: string): void {
  const frame = player(id);
  const box = document.createElement("div");
  box.className = "hero-video";
  box.append(frame);
  link.replaceWith(box);
  frame.focus();
}

export function video(link: HTMLAnchorElement): void {
  const id = link.dataset.video;
  if (id === undefined || id === "") return;
  link.addEventListener("click", (event) => {
    event.preventDefault();
    if (matchMedia(LIGHTBOX).matches) lightbox(say("video"), say("video_close"), player(id));
    else inline(link, id);
  });
}
