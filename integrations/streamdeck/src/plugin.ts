import streamDeck from "@elgato/streamdeck";

import { BrightnessKey } from "./actions/brightness.ts";
import { PlayPauseKey } from "./actions/play-pause.ts";
import { PowerKey } from "./actions/power.ts";
import { SceneKey } from "./actions/scene.ts";
import { StopKey } from "./actions/stop.ts";
import { Dimmer } from "./commands/brightness.ts";
import { Inspector } from "./inspector.ts";
import { text } from "./studio/json.ts";
import { Studio } from "./studio/studio.ts";

/** Another controller can change a light, and Studio does not hear about it. */
const REFRESH_MS = 60_000;

const { logger } = streamDeck;
const studio = new Studio((message) => {
  logger.info(message);
});
const dimmer = new Dimmer(studio);
const power = new PowerKey(studio);
const levels = [new BrightnessKey(studio, dimmer, 1), new BrightnessKey(studio, dimmer, -1)];
const keys = [power, ...levels, new SceneKey(studio), new PlayPauseKey(studio), new StopKey(studio)];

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
  }, 100);
};
streamDeck.ui.onSendToPlugin((event) => {
  inspector.take(event.payload).catch(report);
});
setInterval(() => {
  const shown = [power, ...levels].some((key) => [...key.actions].length > 0);
  if (shown && studio.link === "online") studio.readLights().catch(report);
}, REFRESH_MS);

studio.use(access);
await studio.run();
