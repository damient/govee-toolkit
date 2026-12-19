import { hue } from "./model.ts";

export interface Paint {
  canvas: string;
  floor: string;
  wallA: string;
  wallB: string;
  grid: string;
  text: string;
  muted: string;
  accent: string;
}


/** A canvas cannot read a token that holds `light-dark()`: a probe resolves it. The probe must sit under the page. */
export function paint(root: HTMLElement): Paint {
  const probe = document.createElement("span");
  probe.hidden = true;
  root.append(probe);
  const style = getComputedStyle(probe);
  const read = (token: string): string => {
    probe.style.color = `var(${token})`;
    return style.color;
  };
  const out: Paint = {
    canvas: read("--stage-canvas"),
    floor: read("--stage-floor"),
    wallA: read("--stage-wall-a"),
    wallB: read("--stage-wall-b"),
    grid: read("--line"),
    text: read("--text"),
    muted: read("--muted"),
    accent: read("--ember"),
  };
  probe.remove();
  return out;
}

export const colorOf = (id: string, alpha = 1): string => `hsla(${hue(id)}, 90%, 62%, ${alpha})`;
