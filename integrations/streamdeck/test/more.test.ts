import assert from "node:assert/strict";
import { join } from "node:path";
import { test } from "node:test";

import { autopilot, isActive } from "../src/commands/autopilot.ts";
import { dreamview, isRunning } from "../src/commands/dreamview.ts";
import { isLit } from "../src/commands/lights.ts";
import { show } from "../src/commands/look.ts";
import { Switch } from "../src/commands/power.ts";
import { Swatch } from "../src/swatch.ts";
import { connected } from "./connected.ts";
import { type FakeStudio, until } from "./studio.ts";

const bodies = (fake: FakeStudio): unknown[] => fake.calls.map((call) => call.body);
const paths = (fake: FakeStudio): string[] => fake.calls.map((call) => call.path);

test("a key of a room reaches the lights of the room alone", async (t) => {
  const { fake, studio } = await connected(t);
  assert.equal(isLit(studio), true);
  assert.equal(isLit(studio, "room-1"), false);
  await new Switch(studio, "room-1").press("toggle");
  assert.deepEqual(bodies(fake), [{ ids: ["B"], power: true, transition: true }]);
  await assert.rejects(new Switch(studio, "gone").press("on"), /room is gone/u);
});

test("a color goes to the lights that take one, and a white stays in the range of each light", async (t) => {
  const { fake, studio } = await connected(t);
  await show(studio, "", { color: "#ff0000" });
  await show(studio, "", { kelvin: 5000 });
  assert.deepEqual(bodies(fake), [
    { ids: ["A"], power: true, color: "#ff0000", transition: true },
    { ids: ["A"], power: true, color_temp: 5000, transition: true },
    { ids: ["B"], power: true, color_temp: 4000, transition: true },
  ]);
  await assert.rejects(show(studio, "room-1", { color: "#ff0000" }), /no light takes/u);
});

test("a light with colors alone takes white as a color", async (t) => {
  const { fake, studio } = await connected(t);
  const light = studio.lights.get("A");
  assert.ok(light !== undefined);
  light.white = null;
  await show(studio, "", { kelvin: 3000 });
  assert.deepEqual(bodies(fake), [
    { ids: ["A"], power: true, color: "#ffffff", transition: true },
    { ids: ["B"], power: true, color_temp: 3000, transition: true },
  ]);
});

test("DreamView starts, stops, and changes its mode", async (t) => {
  const { fake, studio } = await connected(t);
  await dreamview(studio, "screen", "off");
  await dreamview(studio, "screen", "toggle");
  await dreamview(studio, "screen", "on");
  assert.equal(isRunning(studio, "screen"), true);
  assert.equal(isRunning(studio, "music"), false);
  await dreamview(studio, "music", "off");
  await assert.rejects(dreamview(studio, "music", "on"), /permission/u);
  assert.equal(isRunning(studio, null), false);
  assert.deepEqual(paths(fake), ["/dreamview/start", "/dreamview/stop", "/dreamview/start"]);
  assert.deepEqual(bodies(fake), [{ mode: "screen" }, {}, { mode: "music" }]);
});

test("Autopilot starts and stops a program, and stops all with none", async (t) => {
  const { fake, studio } = await connected(t);
  await assert.rejects(autopilot(studio, "", "on"), /no program/u);
  await autopilot(studio, "p1", "toggle");
  assert.equal(isActive(studio, "p1"), true);
  assert.equal(isActive(studio, "p2"), false);
  await autopilot(studio, "p1", "on");
  await autopilot(studio, "", "off");
  assert.equal(isActive(studio, ""), false);
  assert.deepEqual(paths(fake), ["/autopilot/start", "/autopilot/stop"]);
  assert.deepEqual(bodies(fake), [{ program: "p1" }, {}]);
});

test("an event of Autopilot marks the programs that run", async (t) => {
  const { fake, studio } = await connected(t);
  fake.publish({ kind: "autopilot", status: { state: "running", running: [{ program: "p2" }] } });
  await until(() => isActive(studio, "p2"), "running program");
  assert.equal(isActive(studio, "p1"), false);
});

test("the image of a color key takes its color", () => {
  const swatch = new Swatch(join(import.meta.dirname, "../com.gvetk.studio.sdPlugin/imgs/actions"));
  assert.ok(decodeURIComponent(swatch.color("#ff0000", false)).includes('stop-color="#ff0000"'));
  assert.ok(!/FROM|TO"|MARK/u.test(decodeURIComponent(swatch.white(2700, true))));
  assert.ok(decodeURIComponent(swatch.white(2000, false)).includes('stop-color="#ffb46b"'));
});
