import { mkdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { isObject } from "./src/studio/json.ts";

const INK = ["#232a3b", "#0a0d14"] as const;
const CYAN = ["#00d6c4", "#0a5f9e"] as const;
const EMBER = ["#ff8a1f", "#e02b00"] as const;
const DUSK = ["#8f3310", "#2a0f16"] as const;
const VIOLET = ["#7c5cff", "#33187f"] as const;
const MAGENTA = ["#c04be0", "#4a1a8c"] as const;
const LIVE = ["#00d6c4", "#7c5cff"] as const;
const GREEN = ["#2fd46f", "#0b5f5c"] as const;
const RED = ["#ff4a3d", "#7d0f2c"] as const;

type Gradient = readonly [string, string];

interface Mark {
  d: string;
  /** The side of the icon, on a key of 72. */
  size: number;
  x: number;
  y: number;
  solid?: boolean;
  color?: string;
}

const mark = ({ d, size, x, y, solid = false, color = "#fff" }: Mark): string =>
  `<path transform="translate(${String(x)} ${String(y)}) scale(${String(size / 24)})" d="${d}" fill="${solid ? color : "none"}" stroke="${color}" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>`;

/** `lit` adds the ring of a scene that plays. */
function key([from, to]: Gradient, marks: Mark[], lit = false): string {
  const ring = lit ? '<rect x="2" y="2" width="68" height="68" rx="9" fill="none" stroke="#fff" stroke-width="3"/>' : "";
  return (
    '<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" viewBox="0 0 72 72"><defs>' +
    `<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient>` +
    '<radialGradient id="h" cx=".25" cy="0" r=".9"><stop offset="0" stop-color="#fff" stop-opacity=".22"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>' +
    `</defs><rect width="72" height="72" fill="url(#g)"/><rect width="72" height="72" fill="url(#h)"/>${ring}${marks.map((item) => mark(item)).join("")}</svg>\n`
  );
}

/** `src/swatch.ts` replaces the three words with colors. */
const template = (marks: Mark[]): string =>
  '<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" viewBox="0 0 72 72"><defs>' +
  '<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset=".35" stop-color="FROM"/><stop offset="1" stop-color="TO"/></linearGradient>' +
  `</defs><rect width="72" height="72" fill="url(#g)"/>${marks.map((item) => mark({ ...item, color: "MARK" })).join("")}</svg>\n`;

/** Stream Deck takes a white icon in its list of actions. */
const listed = (d: string): string =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24">${mark({ d, size: 24, x: 0, y: 0 })}</svg>\n`;

const center = (d: string, more: Partial<Mark> = {}): Mark => ({ d, size: 38, x: 17, y: 17, ...more });
/** For a key with a title: leaves the bottom to it. The other images are for a key with none. */
const above = (d: string, size = 28): Mark => ({ d, size, x: 36 - size / 2, y: 9 });

type Icon = (name: string) => string;

const MUTED = "#9aa3b8";

function lightImages(of: Icon): Record<string, string> {
  const [power, sun, palette, bulb] = [of("POWER"), of("SUN"), of("PALETTE"), of("BULB")];
  const [autopilot, live] = [of("AUTOPILOT"), of("LIVE")];
  const [middle, high] = [20, 10];
  const level = (sign: string, y: number): Mark[] => [
    { d: sun, size: 32, x: 10, y },
    { d: sign, size: 22, x: 42, y: y + 5 },
  ];
  return {
    power: listed(power),
    "power-off": key(INK, [center(power, { color: "#9aa3b8" })]),
    "power-on": key(CYAN, [center(power)]),
    "power-off-room": key(INK, [{ ...above(power), color: MUTED }]),
    "power-on-room": key(CYAN, [above(power)]),
    color: listed(palette),
    "color-key": key(EMBER, [center(palette)]),
    "color-template": template([center(palette)]),
    "color-template-room": template([above(palette)]),
    "white-template": template([center(bulb)]),
    "white-template-room": template([above(bulb)]),
    dreamview: listed(live),
    "dreamview-off": key(INK, [{ ...above(live, 32), color: MUTED }]),
    "dreamview-on": key(LIVE, [above(live, 32)]),
    autopilot: listed(autopilot),
    "autopilot-off": key(INK, [center(autopilot, { color: MUTED })]),
    "autopilot-on": key(GREEN, [center(autopilot)]),
    "autopilot-off-named": key(INK, [{ ...above(autopilot), color: MUTED }]),
    "autopilot-on-named": key(GREEN, [above(autopilot)]),
    "brightness-down": listed(sun),
    "brightness-down-key": key(DUSK, level("M5 12h14", middle)),
    "brightness-down-level": key(DUSK, level("M5 12h14", high)),
    "brightness-up": listed(sun),
    "brightness-up-key": key(EMBER, level(of("PLUS"), middle)),
    "brightness-up-level": key(EMBER, level(of("PLUS"), high)),
  };
}

function sceneImages(of: Icon): Record<string, string> {
  const [basic, stage, play, stop] = [of("SPARKLES"), of("STAGE"), of("PLAY"), of("STOP")];
  return {
    scene: listed(stage),
    "scene-key": key(VIOLET, [center(stage)]),
    "scene-basic": key(MAGENTA, [above(basic)]),
    "scene-basic-active": key(MAGENTA, [above(basic)], true),
    "scene-stage": key(VIOLET, [above(stage)]),
    "scene-stage-active": key(VIOLET, [above(stage)], true),
    "play-pause": listed(play),
    play: key(INK, [center(play, { solid: true })]),
    pause: key(CYAN, [center(of("PAUSE"), { solid: true })]),
    stop: listed(stop),
    "stop-key": key(RED, [center(stop, { solid: true, size: 30, x: 21, y: 21 })]),
  };
}

/** The `d` of each icon of Studio, by name. */
async function iconsOf(files: string[]): Promise<Icon> {
  const modules: unknown[] = await Promise.all(files.map((file) => import(pathToFileURL(file).href)));
  const paths = Object.assign({}, ...modules) as unknown;
  if (!isObject(paths)) throw new TypeError("no icon");
  const pages = isObject(paths["PAGE_ICONS"]) ? paths["PAGE_ICONS"] : {};
  const live = isObject(pages["live"]) ? pages["live"]["d"] : undefined;
  return (name) => {
    const d = name === "LIVE" ? live : paths[name];
    if (typeof d !== "string") throw new TypeError(`Studio has no icon ${name}`);
    return d;
  };
}

/** Draws the images of the actions from the paths of the icons of Studio. */
export async function drawIcons(folder: string, files: string[]): Promise<void> {
  const of = await iconsOf(files);
  const images = { ...lightImages(of), ...sceneImages(of) };
  await rm(folder, { recursive: true, force: true });
  await mkdir(folder, { recursive: true });
  await Promise.all(Object.entries(images).map(([name, svg]) => writeFile(join(folder, `${name}.svg`), svg)));
}
