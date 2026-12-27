import { join } from "node:path";

import streamDeck from "@elgato/streamdeck";

import { AutopilotKey } from "./actions/autopilot.ts";
import { BrightnessKey } from "./actions/brightness.ts";
import { ColorKey } from "./actions/color.ts";
import { DreamviewKey } from "./actions/dreamview.ts";
import { PlayPauseKey } from "./actions/play-pause.ts";
import { PowerKey } from "./actions/power.ts";
import { SceneKey } from "./actions/scene.ts";
import { StopKey } from "./actions/stop.ts";
import { Dimmer } from "./commands/brightness.ts";
import { Inspector } from "./inspector.ts";
import { text } from "./studio/json.ts";
import { Studio } from "./studio/studio.ts";
import { Swatch } from "./swatch.ts";

/** Another controller can change a light, or a light can come back, and Studio does not hear about it. */
const REFRESH_MS = 60_000;

const { logger } = streamDeck;
const studio = new Studio((message) => {
  logger.info(message);
});
const dimmer = new Dimmer(studio);
const power = new PowerKey(studio);
const levels = [new BrightnessKey(studio, dimmer, 1), new BrightnessKey(studio, dimmer, -1)];
const color = new ColorKey(studio, new Swatch(join(import.meta.dirname, "../imgs/actions")));
const keys = [
  power,
  ...levels,
  color,
  new SceneKey(studio),
  new PlayPauseKey(studio),
  new StopKey(studio),
  new DreamviewKey(studio),
  new AutopilotKey(studio),
];

for (const key of keys) streamDeck.actions.registerAction(key);
await streamDeck.connect();

const saved = await streamDeck.settings.getGlobalSettings();
const access = { address: text(saved["address"]) ?? "", cookie: text(saved["cookie"]) ?? "" };
const inspector = new Inspector(studio, access);

const report = (error: unknown): void => {
  logger.warn(String(error));
};

let drawing = false;
studio.changed = () => {
  // One change often brings several events.
  if (drawing) return;
  drawing = true;
  setTimeout(() => {
    drawing = false;
    Promise.all([...keys.map((key) => key.drawAll()), inspector.show()]).catch(report);
  }, 20);
};
// The request of the pane can come before Stream Deck says that the pane is open.
streamDeck.ui.onDidAppear(() => {
  logger.info(`settings: ${studio.link}, ${String(studio.scenes.length)} scenes`);
  inspector.show().catch(report);
});
streamDeck.ui.onSendToPlugin((event) => {
  inspector.take(event.payload).catch(report);
});
setInterval(() => {
  const shown = [power, ...levels, color].some((key) => [...key.actions].length > 0);
  if (shown && studio.link === "online") studio.readLights().catch(report);
}, REFRESH_MS);

studio.use(access);
await studio.run();
