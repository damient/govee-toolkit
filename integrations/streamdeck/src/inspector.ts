import streamDeck from "@elgato/streamdeck";

import { originOf } from "./studio/address.ts";
import { Refused, login } from "./studio/client.ts";
import { isObject, text } from "./studio/json.ts";
import { keyOf } from "./studio/model.ts";
import type { Access, Studio } from "./studio/studio.ts";

/** In English: the pane translates it. */
function reason(error: unknown): string {
  if (!(error instanceof Refused)) return "Studio does not answer at this address.";
  if (error.code === "access_wrong") return "This code is not the right one.";
  return error.code === "access_wait" ? "Too many wrong codes. Wait a few minutes, then try again." : "Studio refused the code.";
}

/** The settings pane of a key: the state of the link, the lists of scenes, rooms and programs, the address and the access code. */
export class Inspector {
  readonly #studio: Studio;
  #access: Access;

  constructor(studio: Studio, access: Access) {
    this.#studio = studio;
    this.#access = access;
  }

  async show(problem = ""): Promise<void> {
    if (streamDeck.ui.action === undefined) return;
    const { link, server, scenes, rooms, programs } = this.#studio;
    await streamDeck.ui.sendToPropertyInspector({
      link,
      origin: server?.origin ?? "",
      address: this.#access.address,
      problem,
      rooms: rooms.map(({ id, name }) => ({ key: id, name })),
      programs: programs.map(({ id, name }) => ({ key: id, name })),
      scenes: scenes.map((scene) => ({ key: keyOf(scene), kind: scene.kind, name: scene.name, title: scene.title })),
    });
  }

  async take(message: unknown): Promise<void> {
    if (!isObject(message)) return;
    const address = text(message["address"]);
    const code = text(message["code"]);
    if (address !== null) await this.#connect(address.trim());
    else if (code === null) await this.show();
    else await this.#login(code.trim());
  }

  async #connect(address: string): Promise<void> {
    if (address !== "" && originOf(address) === null) {
      await this.show("This address is not valid. Example: 192.168.1.20:4080");
      return;
    }
    // The cookie of one server must not go to another one.
    await this.#keep(address === this.#access.address ? this.#access : { address, cookie: "" });
  }

  async #login(code: string): Promise<void> {
    const origin = this.#studio.server?.origin;
    if (origin === undefined) return;
    const { address } = this.#access;
    try {
      const cookie = await login(origin, code);
      if (address === this.#access.address) await this.#keep({ address, cookie });
    } catch (error) {
      await this.show(reason(error));
    }
  }

  async #keep(access: Access): Promise<void> {
    this.#access = access;
    await streamDeck.settings.setGlobalSettings({ ...access });
    this.#studio.use(access);
  }
}
