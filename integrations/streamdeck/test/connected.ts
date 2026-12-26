import type { TestContext } from "node:test";

import { Studio } from "../src/studio/studio.ts";
import { FakeStudio, until } from "./studio.ts";

/** A `Studio` that read everything from a fake one. */
export async function connected(t: TestContext): Promise<{ fake: FakeStudio; studio: Studio }> {
  const fake = new FakeStudio();
  const address = await fake.start();
  const studio = new Studio(() => {}, 20);
  studio.use({ address, cookie: "" });
  const run = studio.run();
  t.after(async () => {
    studio.close();
    fake.stop();
    await run;
  });
  await until(() => studio.lights.size === 2 && studio.scenes.length === 3 && studio.players.length === 1 && studio.rooms.length === 1 && studio.programs.length === 2, "first read");
  return { fake, studio };
}
