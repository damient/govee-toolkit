import assert from "node:assert/strict";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

import { Switch } from "../src/commands/power.ts";
import { Studio } from "../src/studio/studio.ts";
import { connected } from "./connected.ts";
import { FakeStudio, until } from "./studio.ts";

test("a command waits for a server that restarts, and the lights stay", async (t) => {
  const { fake, studio } = await connected(t);
  const port = Number(new URL(studio.server?.origin ?? "").port);
  fake.stop();
  await until(() => studio.link === "offline", "the end of the link");
  assert.equal(studio.lights.size, 2);
  const next = new FakeStudio();
  t.after(() => {
    next.stop();
  });
  const press = studio.ready().then(() => new Switch(studio).press("off"));
  await sleep(100);
  await next.start(port);
  await press;
  assert.deepEqual(next.calls.map((call) => call.body), [{ ids: ["A", "B"], power: false, transition: true }]);
});

test("a wait for Studio ends", async () => {
  const studio = new Studio(() => {}, 20);
  await studio.ready(30);
  assert.equal(studio.link, "offline");
});
