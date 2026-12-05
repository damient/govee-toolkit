import { Failure, request, send } from "./http.ts";
import { listOf } from "./api.ts";

/** The Wi-Fi network that the server gives to a light. The password stays on the server. */
export interface Wifi {
  network: string | null;
  saved: boolean;
}

export interface Credentials {
  network: string;
  password: string;
}

/** A light that answered a `ble` scan and that no `lan` scan or configuration knows. */
export interface Nearby {
  /** The handle of the platform for the peripheral. It is not the device ID. */
  endpoint: string;
  sku: string;
  /** The name that the light advertises. */
  advertised: string;
  family: string | null;
  /** The device file declares what a walk sends over `ble`: `POST /api/ble/{endpoint}/identify` can light it. */
  identify: boolean;
}

/** A light of the configuration that a `ble` scan hears. */
export interface Added {
  id: string;
  /** The handle of the platform for the peripheral. */
  endpoint: string;
  /** `POST /api/ble/{endpoint}/identify` can light it. */
  identify: boolean;
}

/** What `POST /api/provision` did. */
export interface Provisioned {
  /** The device ID on the network, when a `lan` scan found the light. */
  id: string | null;
  joined: "yes" | "no" | "unknown";
  /** `manual`: the device file declares no command for LAN Control, so the user turns it on in the Govee Home app. */
  lan_control: "on" | "manual";
  reachable: boolean;
}

const text = (value: unknown): value is string => typeof value === "string";
const nullable = (value: unknown): value is string | null => value === null || typeof value === "string";

function isWifi(value: unknown): value is Wifi {
  return typeof value === "object" && value !== null && "network" in value && nullable(value.network) && "saved" in value && typeof value.saved === "boolean";
}

function isNearby(value: unknown): value is Nearby {
  if (typeof value !== "object" || value === null) return false;
  return (
    "endpoint" in value &&
    text(value.endpoint) &&
    "sku" in value &&
    text(value.sku) &&
    "advertised" in value &&
    text(value.advertised) &&
    "family" in value &&
    nullable(value.family) &&
    "identify" in value &&
    typeof value.identify === "boolean"
  );
}

function isAdded(value: unknown): value is Added {
  return typeof value === "object" && value !== null && "id" in value && text(value.id) && "endpoint" in value && text(value.endpoint) && "identify" in value && typeof value.identify === "boolean";
}

const JOINED = new Set(["yes", "no", "unknown"]);
const CONTROL = new Set(["on", "manual"]);

function isProvisioned(value: unknown): value is Provisioned {
  if (typeof value !== "object" || value === null) return false;
  return (
    "id" in value &&
    nullable(value.id) &&
    "joined" in value &&
    JOINED.has(String(value.joined)) &&
    "lan_control" in value &&
    CONTROL.has(String(value.lan_control)) &&
    "reachable" in value &&
    typeof value.reachable === "boolean"
  );
}

function asWifi(body: unknown): Wifi {
  if (!isWifi(body)) throw new Failure("unreadable");
  return body;
}

/** `GET /api/wifi`. */
export async function wifi(): Promise<Wifi> {
  return asWifi(await request("/api/wifi"));
}

/** `PUT /api/wifi`. Only the computer of the server can change it. */
export async function saveWifi(credentials: Credentials): Promise<Wifi> {
  return asWifi(await send("/api/wifi", "PUT", JSON.stringify(credentials)));
}

/** `GET /api/scan/ble`: answers when the `ble` scan window ends. */
export async function nearby(): Promise<Nearby[]> {
  const list = listOf(await request("/api/scan/ble"));
  if (!list.every((item) => isNearby(item))) throw new Failure("unreadable");
  return list;
}

/** `GET /api/scan/ble/added`: answers when the `ble` scan window ends. */
export async function added(): Promise<Added[]> {
  const list = listOf(await request("/api/scan/ble/added"));
  if (!list.every((item) => isAdded(item))) throw new Failure("unreadable");
  return list;
}

/** `GET /api/scan/lan/{id}`: `true` when the light answers on the network, `false` after a minute. */
export async function reachable(id: string): Promise<boolean> {
  const body = await request(`/api/scan/lan/${encodeURIComponent(id)}`);
  if (typeof body !== "object" || body === null || !("reachable" in body) || typeof body.reachable !== "boolean") throw new Failure("unreadable");
  return body.reachable;
}

/**
 * `POST /api/provision/{endpoint}`. Without `credentials`, the server uses the saved network.
 * Answers after up to a minute. `search: false` answers after the join report, with no search on the network.
 */
export async function provision(endpoint: string, credentials?: Credentials & { save: boolean }, search = true): Promise<Provisioned> {
  const body = await send(`/api/provision/${encodeURIComponent(endpoint)}`, "POST", JSON.stringify({ ...credentials, ...(search ? {} : { search: false }) }));
  if (!isProvisioned(body)) throw new Failure("unreadable");
  return body;
}

/** `POST /api/ble/{endpoint}/identify`: the light shows a color for some seconds. */
export async function identifyNearby(endpoint: string): Promise<void> {
  await send(`/api/ble/${encodeURIComponent(endpoint)}/identify`, "POST", "");
}
