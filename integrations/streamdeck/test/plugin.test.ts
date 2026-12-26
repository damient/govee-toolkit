import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, readFileSync } from "node:fs";
import type { AddressInfo } from "node:net";
import { join } from "node:path";
import { test } from "node:test";

import { WebSocketServer } from "ws";

import { keyOf } from "../src/studio/model.ts";
import { FakeStudio, until } from "./studio.ts";

const root = join(import.meta.dirname, "..");
const folder = join(root, "com.gvetk.studio.sdPlugin");
const read = (path: string): Record<string, unknown> => JSON.parse(readFileSync(path, "utf8")) as Record<string, unknown>;

interface Message {
  event: string;
  context?: string;
  payload?: Record<string, unknown>;
}

test("the manifest carries the version of the package", () => {
  assert.equal(read(join(folder, "manifest.json"))["Version"], `${String(read(join(root, "package.json"))["version"])}.0`);
});

test("each action has its images", () => {
  const actions = read(join(folder, "manifest.json"))["Actions"] as { Icon: string; States: { Image: string }[] }[];
  for (const image of actions.flatMap((action) => action.States.map((state) => state.Image).concat(action.Icon))) {
    assert.ok(existsSync(join(folder, `${image}.svg`)), image);
  }
});

test("the built plugin draws a key, and a press reaches Studio", async (t) => {
  const fake = new FakeStudio();
  const address = await fake.start();
  const deck = new WebSocketServer({ port: 0, host: "127.0.0.1" });
  await once(deck, "listening");
  const info = {
    application: { font: "", language: "en", platform: "mac", platformVersion: "15", version: "8.0.0.1" },
    colors: {},
    devicePixelRatio: 2,
    devices: [{ id: "deck", name: "Deck", size: { columns: 5, rows: 3 }, type: 0 }],
    plugin: { uuid: "com.gvetk.studio", version: "0.1.0.0" },
  };
  const port = String((deck.address() as AddressInfo).port);
  const plugin = spawn(
    process.execPath,
    ["bin/plugin.js", "-port", port, "-pluginUUID", "plugin", "-registerEvent", "registerPlugin", "-info", JSON.stringify(info)],
    { cwd: folder, stdio: "inherit" },
  );
  t.after(() => {
    plugin.kill();
    deck.close();
    fake.stop();
  });

  const [socket] = (await once(deck, "connection")) as [import("ws").WebSocket];
  const seen: Message[] = [];
  const say = (message: object): void => {
    socket.send(JSON.stringify(message));
  };
  const settings: Record<string, object> = {
    power: {},
    scene: { scene: keyOf({ kind: "stage", id: "storm", track: "rain" }), name: "Storm" },
  };
  const key = (event: string, name: string): object => ({
    event,
    action: `com.gvetk.studio.${name}`,
    context: name,
    device: "deck",
    payload: { controller: "Keypad", coordinates: { column: 0, row: 0 }, isInMultiAction: false, resources: {}, settings: settings[name], state: 0 },
  });
  socket.on("message", (data) => {
    const message = JSON.parse((data as Buffer).toString()) as Message & { id?: string };
    seen.push(message);
    if (message.event === "getGlobalSettings") say({ event: "didReceiveGlobalSettings", id: message.id, payload: { settings: { address, cookie: "" } } });
    if (message.event === "getSettings") say({ ...key("didReceiveSettings", message.context ?? ""), id: message.id });
  });
  const got = (event: string, context: string, value: unknown): boolean =>
    seen.some((m) => m.event === event && m.context === context && Object.values(m.payload ?? {}).includes(value));

  say(key("willAppear", "power"));
  say(key("willAppear", "scene"));
  await until(() => got("setState", "power", 1), "state of the power key");
  await until(() => got("setTitle", "scene", "Storm"), "title of the scene key");

  // The request of the pane can come first.
  say({ event: "sendToPlugin", action: "com.gvetk.studio.scene", context: "scene", payload: { ask: true } });
  say({ event: "propertyInspectorDidAppear", action: "com.gvetk.studio.scene", context: "scene", device: "deck" });
  const listed = (): unknown => seen.findLast((m) => m.event === "sendToPropertyInspector")?.payload?.["scenes"];
  await until(() => Array.isArray(listed()) && (listed() as unknown[]).length === 3, "scenes of the settings pane");

  say(key("keyDown", "scene"));
  await until(() => got("setImage", "scene", "imgs/actions/scene-stage-active.svg"), "image of the scene that plays");
  say(key("keyDown", "power"));
  await until(() => fake.calls.at(-1)?.path === "/apply", "press");
  assert.deepEqual(fake.calls.at(-1)?.body, { ids: ["A", "B"], power: false, transition: true });

  fake.refuse = "dreamview";
  say(key("keyDown", "power"));
  await until(() => seen.some((m) => m.event === "showAlert" && m.context === "power"), "alert");
});
