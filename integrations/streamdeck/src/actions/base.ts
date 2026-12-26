import streamDeck, { type Action, type DidReceiveSettingsEvent, type KeyAction, type KeyDownEvent, SingletonAction, type WillAppearEvent } from "@elgato/streamdeck";

import type { Power } from "../commands/power.ts";
import type { Studio } from "../studio/studio.ts";

export const PLUGIN = "com.gvetk.studio";

type Settings = Record<string, string>;

export interface Look {
  /** For a key with two states in the manifest. */
  state?: 0 | 1;
  /** A path in the plugin, or a data URI. `null` for the image of the manifest. */
  image?: string | null;
  title?: string;
}

/** `desired` wins: it is the state of a key in a multi-action. */
export function wantedOf(setting: string | undefined, desired: 0 | 1 | null): Power {
  if (desired !== null) return desired === 1 ? "on" : "off";
  return setting === "on" || setting === "off" ? setting : "toggle";
}

/** A key that draws itself from the state of Studio and sends one command at a press. */
export abstract class StudioKey<T extends Settings = Settings> extends SingletonAction<T> {
  override readonly manifestId: string;
  protected readonly studio: Studio;
  readonly #drawn = new Map<string, string>();
  /** A press waits for Studio. The next ones on this key would undo it. */
  #waiting = false;

  constructor(id: string, studio: Studio) {
    super();
    this.manifestId = `${PLUGIN}.${id}`;
    this.studio = studio;
  }

  abstract look(settings: Partial<T>): Look;
  /** `desired` is the state that the user picked for a key in a multi-action, else `null`. */
  abstract press(settings: Partial<T>, desired: 0 | 1 | null): Promise<void>;

  /** Sends what changed alone: Stream Deck takes 10 images a second at most. */
  async draw(action: Action<T>, settings: Partial<T>): Promise<void> {
    if (!action.isKey() || action.isInMultiAction()) return;
    const look = this.look(settings);
    const drawn = JSON.stringify(look);
    if (this.#drawn.get(action.id) === drawn) return;
    this.#drawn.set(action.id, drawn);
    await this.#show(action, look);
  }

  async #show(action: KeyAction<T>, look: Look): Promise<void> {
    if (look.state !== undefined) await action.setState(look.state);
    if (look.image !== undefined) await action.setImage(look.image ?? undefined);
    if (look.title !== undefined) await action.setTitle(look.title);
  }

  async drawAll(): Promise<void> {
    await Promise.all([...this.actions].map(async (action) => this.draw(action, await action.getSettings())));
  }

  override async onWillAppear(ev: WillAppearEvent<T>): Promise<void> {
    this.#drawn.delete(ev.action.id);
    await this.draw(ev.action, ev.payload.settings);
  }

  override async onDidReceiveSettings(ev: DidReceiveSettingsEvent<T>): Promise<void> {
    await this.draw(ev.action, ev.payload.settings);
  }

  override async onKeyDown(ev: KeyDownEvent<T>): Promise<void> {
    const { payload } = ev;
    const desired = payload.isInMultiAction ? (payload.userDesiredState === 1 ? 1 : 0) : null;
    if (this.#waiting) return;
    try {
      if (this.studio.link === "offline") {
        this.#waiting = true;
        await this.studio.ready().finally(() => {
          this.#waiting = false;
        });
      }
      await this.press(payload.settings, desired);
    } catch (error) {
      streamDeck.logger.error(`${this.manifestId}: ${String(error)}`);
      await ev.action.showAlert();
    }
  }
}
