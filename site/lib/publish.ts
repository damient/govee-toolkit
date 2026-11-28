// Moves a finished build to `dist/`. Two builds can publish at once
// (`npm run dev` beside `tools/qa-site.sh`): a lock file makes the second
// wait until the first has done its two renames.

import { existsSync } from "node:fs";
import { readFile, rename, rm, writeFile } from "node:fs/promises";
import { setTimeout as sleep } from "node:timers/promises";
import { dist } from "./config.ts";

const previous = `${dist}.previous`;
const lock = `${dist}.lock`;

/** Replaces `dist/` with `out`. `dist/` is missing for microseconds, not for a whole build. */
export async function publish(out: string): Promise<void> {
  await take();
  try {
    await rm(previous, { recursive: true, force: true });
    if (existsSync(dist)) await rename(dist, previous);
    await rename(out, dist);
    await rm(previous, { recursive: true, force: true });
  } finally {
    await rm(lock, { force: true });
  }
}

/** True while the process runs. */
export function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    // `EPERM`: the process exists and belongs to another user.
    return code(error) === "EPERM";
  }
}

// The `wx` flag creates the file or fails, so one process holds it. A build
// stopped during its renames leaves the file: its process is gone, so the
// file is stale.
async function take(): Promise<void> {
  try {
    await writeFile(lock, String(process.pid), { flag: "wx" });
    return;
  } catch (error) {
    if (code(error) !== "EEXIST") throw error;
  }
  const holder = Number(await readFile(lock, "utf8").catch(() => ""));
  if (holder > 0 && !alive(holder)) await rm(lock, { force: true });
  else await sleep(20);
  await take();
}

const code = (error: unknown): unknown => (error instanceof Error && "code" in error ? error.code : undefined);
