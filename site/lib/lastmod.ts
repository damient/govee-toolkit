// The `lastmod` of the sitemap: the date of the last commit that touched the
// files a page is built from. The layout and the strings are not counted: a
// change there touches every page and says nothing about one of them.

import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { repo } from "./config.ts";
import type { Device } from "./types.ts";

/** The directory of the device files. A page that lists models reads all of it. */
export const DEVICES_DIR = join(repo, "devices");

/** The date of the last commit under any of `paths`, or `null` when git cannot tell. */
export type Dates = (paths: readonly string[]) => string | null;

const git = (...args: string[]): string =>
  execFileSync("git", ["-C", repo, ...args], { encoding: "utf8", maxBuffer: 64 << 20 });

const unknown: Dates = () => null;

/**
 * Reads the history once. A shallow clone gives every file the date of its one
 * commit, so it gives no date at all.
 */
export function gitDates(): Dates {
  const latest = new Map<string, string>();
  try {
    if (git("rev-parse", "--is-shallow-repository").trim() !== "false") return unknown;
    let date = "";
    for (const line of git("log", "--format=%x01%cI", "--name-only", "--", "site/src/pages", "site/content", "devices").split("\n")) {
      if (line.startsWith("\u0001")) date = line.slice(1);
      else if (line !== "" && !latest.has(line)) latest.set(line, date);
    }
  } catch {
    return unknown;
  }
  return (paths) => {
    const wanted = paths.map((path) => relative(repo, path).split(sep).join("/"));
    let best: string | null = null;
    for (const [file, date] of latest) {
      const hit = wanted.some((w) => file === w || file.startsWith(`${w}/`));
      if (hit && (best === null || Date.parse(date) > Date.parse(best))) best = date;
    }
    return best;
  };
}

/** The files a model page is built from: its device file, or the listing, and its family. */
export function deviceSources(device: Device): string[] {
  const own = device.listing === undefined
    ? join(DEVICES_DIR, `${device.sku}.yaml`)
    : join(DEVICES_DIR, "listed", `${device.listing}.yaml`);
  const family = device.family === undefined ? [] : [join(DEVICES_DIR, "families", `${device.family}.yaml`)];
  return existsSync(own) ? [own, ...family] : [DEVICES_DIR];
}
