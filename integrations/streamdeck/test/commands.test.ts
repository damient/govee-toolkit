import assert from "node:assert/strict";
import { test } from "node:test";

import { Dimmer, meanLevel, nextLevel } from "../src/commands/brightness.ts";
import { isLit } from "../src/commands/lights.ts";
import { playPause, stop } from "../src/commands/player.ts";
import { Switch } from "../src/commands/power.ts";
import { playScene } from "../src/commands/scene.ts";
import { candidates, originOf } from "../src/studio/address.ts";
import { login } from "../src/studio/client.ts";
import { events } from "../src/studio/events.ts";
import { keyOf } from "../src/studio/model.ts";
import { wrap } from "../src/title.ts";
import { connected } from "./connected.ts";
import { until } from "./studio.ts";

const STAGE = keyOf({ kind: "stage", id: "storm", track: "rain" });

test("an address takes the port of govee-server", () => {
  assert.equal(originOf("192.168.1.20"), "http://192.168.1.20:4080");
  assert.equal(originOf(" http://pi.local:80/studio "), "http://pi.local");
  assert.equal(originOf("https://pi.local"), "https://pi.local");
  assert.equal(originOf("not an address"), null);
  assert.deepEqual(candidates(""), ["http://127.0.0.1:4090", "http://127.0.0.1:4080"]);
});

test("a step goes to the next multiple, in the bounds of the light", () => {
  assert.equal(nextLevel(43, 1, 10, [1, 100]), 50);
  assert.equal(nextLevel(43, -1, 10, [1, 100]), 40);
  assert.equal(nextLevel(40, -2, 10, [1, 100]), 20);
  assert.equal(nextLevel(5, -1, 10, [1, 100]), 1);
  assert.equal(nextLevel(95, 1, 10, [1, 100]), 100);
});

test("a long name breaks at its spaces", () => {
  assert.equal(wrap("Movie night in the living room"), "Movie night\nin the\nliving room");
  assert.equal(wrap(""), "");
});

test("a silent event stream ends with an error", async () => {
  const stream = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(new TextEncoder().encode('data: {"kind":"pla'));
      controller.enqueue(new TextEncoder().encode('yer"}\n\n'));
    },
  });
  const seen: unknown[] = [];
  for await (const event of events(stream, 50)) seen.push(event);
  assert.deepEqual(seen, [{ kind: "player" }]);
});

test("the toggle turns every light off when one is on, then on", async (t) => {
  const { fake, studio } = await connected(t);
  const all = new Switch(studio);
  await all.press("toggle");
  await all.press("toggle");
  assert.deepEqual(
    fake.calls.map((call) => call.body),
    [
      { ids: ["A", "B"], power: false, transition: true },
      { ids: ["A", "B"], power: true, transition: true },
    ],
  );
});

test("the key shows the new state at once, and a silent light gets no command", async (t) => {
  const { fake, studio } = await connected(t);
  studio.lights.set("C", { id: "C", on: null, brightness: null, range: null, color: true, white: null });
  const all = new Switch(studio);
  const sent = all.press("toggle");
  assert.equal(isLit(studio), false);
  await Promise.all([sent, all.press("toggle"), all.press("toggle")]);
  assert.equal(isLit(studio), false);
  assert.deepEqual(
    fake.calls.map((call) => call.body),
    [{ ids: ["A", "B"], power: false, transition: true }, { ids: ["A", "B"], power: false, transition: true }],
  );
});

test("a refused command puts the real state back", async (t) => {
  const { fake, studio } = await connected(t);
  fake.refuse = "dreamview";
  await assert.rejects(new Switch(studio).press("off"));
  await until(() => isLit(studio), "real state");
});

test("a light that refuses a change stays, and one that does not answer stays out", async (t) => {
  const { fake, studio } = await connected(t);
  fake.failing = { B: { offline: false } };
  await new Switch(studio).press("on");
  await until(() => studio.lights.get("B")?.on === false, "real state");
  fake.failing = { B: { offline: true } };
  await new Switch(studio).press("on");
  assert.equal(studio.lights.get("B")?.on, null);
  assert.equal(studio.lights.get("A")?.on, true);
});

test("fast presses add up, and a light that is off stays off", async (t) => {
  const { fake, studio } = await connected(t);
  const dimmer = new Dimmer(studio);
  await Promise.all([dimmer.press(1, 10), dimmer.press(1, 10), dimmer.press(1, 10)]);
  assert.deepEqual(
    fake.calls.map((call) => call.body),
    [{ ids: ["A"], brightness: 50 }, { ids: ["A"], brightness: 70 }],
  );
  assert.equal(meanLevel(studio), 70);
  fake.lights = { A: { on: false, brightness: 70 } };
  fake.publish({ kind: "applied", ids: ["A"], power: false });
  await until(() => meanLevel(studio) === null, "event");
  await assert.rejects(dimmer.press(1, 10), /no light is on/u);
});

test("a Stage scene plays, then pauses at a second press", async (t) => {
  const { fake, studio } = await connected(t);
  await playScene(studio, STAGE);
  await playScene(studio, STAGE);
  const press = { method: "POST", path: "/player/press", body: { track: "rain", scene: "storm" } };
  assert.deepEqual(fake.calls, [press, press]);
  assert.equal(fake.players[0]?.state, "paused");
});

test("a basic scene plays through its route, and a scene that is gone fails", async (t) => {
  const { fake, studio } = await connected(t);
  await playScene(studio, keyOf({ kind: "basic", id: "scene-1", track: null }));
  assert.deepEqual(fake.calls, [{ method: "POST", path: "/basic-scenes/scene-1/play", body: { transition: true } }]);
  await assert.rejects(playScene(studio, "gone"), /gone/u);
});

test("play, pause and stop reach the player of each output", async (t) => {
  const { fake, studio } = await connected(t);
  await playPause(studio);
  assert.equal(fake.calls.length, 0);
  const paused = { state: "paused", track: "rain", scene: null, device: null };
  const playing = { ...paused, state: "playing", device: "usb 1" };
  fake.players = [paused, playing];
  await playPause(studio);
  await playPause(studio, "play");
  await stop(studio);
  assert.deepEqual(
    fake.calls.map((call) => call.path),
    ["/player/pause?device=usb%201", "/player/stop", "/player/stop?device=usb%201"],
  );
});

test("a refusal of Studio reaches the key", async (t) => {
  const { fake, studio } = await connected(t);
  fake.refuse = "dreamview";
  await assert.rejects(new Switch(studio).press("off"), { name: "Refused", status: 409, code: "dreamview" });
});

test("the link asks for the code, and opens again with the cookie", async (t) => {
  const { fake, studio } = await connected(t);
  fake.code = "123456";
  const address = studio.server?.origin ?? "";
  studio.use({ address, cookie: "" });
  await until(() => studio.link === "code", "request for the code");
  await assert.rejects(login(address, "000000"), { code: "access_wrong" });
  studio.use({ address, cookie: await login(address, "123456") });
  await until(() => studio.link === "online", "link");
});
