import { Failure, request, send } from "./http.ts";
import { anySignal } from "./signal.ts";

export interface Share {
  /** `--listen` opens the server to the network already: the switch does nothing. */
  fixed: boolean;
  shared: boolean;
  /** The address for the other devices, while sharing is on. */
  url: string | null;
  /** This client can switch sharing: `--listen` is not on a network address. */
  control: boolean;
}

function isShare(value: unknown): value is Share {
  if (typeof value !== "object" || value === null) return false;
  return (
    "fixed" in value &&
    typeof value.fixed === "boolean" &&
    "shared" in value &&
    typeof value.shared === "boolean" &&
    "url" in value &&
    (value.url === null || typeof value.url === "string") &&
    "control" in value &&
    typeof value.control === "boolean"
  );
}

function asShare(body: unknown): Share {
  if (!isShare(body)) throw new Failure("unreadable");
  return body;
}

/** `GET /api/share`. */
export async function share(): Promise<Share> {
  return asShare(await request("/api/share"));
}

/** `POST /api/share`: open the server to the network, or close it. */
export async function setShare(shared: boolean): Promise<Share> {
  return asShare(await send("/api/share", "POST", JSON.stringify({ shared })));
}

/** A group of a backup. The names are the ones of `GET /api/backup?content=`. */
export type BackupPart = "devices" | "library" | "live" | "stage" | "autopilot" | "remote" | "settings";

/** The address of the zip that holds `parts`. */
export function backupUrl(parts: readonly BackupPart[]): string {
  return `/api/backup?content=${parts.join(",")}`;
}

/** Writes the groups that the file holds and keeps the others. `file` is a zip, or the JSON file of an older server, which holds every group. */
export async function restore(file: Blob): Promise<void> {
  await send("/api/backup", "POST", file, { "Content-Type": "application/octet-stream" });
}

/** `GET /api/backup/restore`: the server keeps the files from before an import. */
export async function restorable(): Promise<boolean> {
  const answer = await request("/api/backup/restore");
  return typeof answer === "object" && answer !== null && "restorable" in answer && answer.restorable === true;
}

/** `POST /api/welcomed`: the desktop app shows its menu bar icon after it. */
export async function passedWelcome(): Promise<void> {
  await send("/api/welcomed", "POST", "");
}

/** `POST /api/backup/restore`: put back the files from before the last import. */
export async function undoImport(): Promise<void> {
  await send("/api/backup/restore", "POST", "");
}

export interface ResetChoice {
  /** Theme, language and the advanced switch. */
  prefs: boolean;
  /** The `devices:` entries of the configuration file (names, modes, groups), and the rooms. */
  devices: boolean;
  presets: boolean;
  wifi: boolean;
  /** The studio ID, the key and the actions of remote access. */
  remote: boolean;
}

/** `POST /api/reset`. Only the computer of the server can reset. */
export async function reset(choice: ResetChoice): Promise<void> {
  await send("/api/reset", "POST", JSON.stringify(choice));
}

/** A device of the configuration, or a device that answered a `lan` scan. */
export interface Found {
  /** The device ID, as `AA:BB:CC:DD:EE:FF:00:11`. */
  id: string;
  /** `null` for a device of the configuration that gives no SKU. */
  sku: string | null;
  /** The name that the configuration gives it. */
  name: string | null;
  /** The family of its device file, for the icon. */
  family: string | null;
  /** The category of a listed model, for the icon. */
  category: string | null;
  /** The configuration has an entry for it. */
  configured: boolean;
  /** It answered the scan: `null` until a scan ends. */
  online: boolean | null;
  /** The server heard from it and sends to it at once. A change that holds a light at `false` waits for a scan. */
  reachable: boolean;
}

export const labelOf = (light: Found): string => light.name ?? light.sku ?? light.id;

const nullableString = (value: unknown): boolean => value === null || typeof value === "string";

type Record = Pick<Found, "id" | "sku" | "name" | "family">;

function isRecord(value: unknown): value is Record {
  if (typeof value !== "object" || value === null) return false;
  return (
    "id" in value &&
    typeof value.id === "string" &&
    "sku" in value &&
    nullableString(value.sku) &&
    "name" in value &&
    nullableString(value.name) &&
    "family" in value &&
    nullableString(value.family)
  );
}

function isScanned(value: unknown): value is Record & { configured: boolean } {
  return isRecord(value) && "configured" in value && typeof value.configured === "boolean";
}

export function listOf(body: unknown): unknown[] {
  if (typeof body !== "object" || body === null || !("devices" in body) || !Array.isArray(body.devices)) {
    throw new Failure("unreadable");
  }
  return body.devices;
}

function textOf(record: object, key: string): string | null {
  const value: unknown = Reflect.get(record, key);
  return typeof value === "string" ? value : null;
}

const found = (record: Record, configured: boolean, online: boolean | null, reachable: boolean): Found => ({
  id: record.id,
  sku: record.sku,
  name: record.name,
  family: record.family,
  category: textOf(record, "category"),
  configured,
  online,
  reachable,
});

/** `GET /api/devices`: the devices of the configuration, at once, with no scan. */
export async function devices(): Promise<Found[]> {
  const list = listOf(await request("/api/devices"));
  if (!list.every((item) => isRecord(item))) throw new Failure("unreadable");
  return list.map((record) => found(record, true, null, Reflect.get(record, "reachable") === true));
}

/** The system can refuse a scan that comes at once after the answer to its dialog. */
const ANSWER_MS = 1500;

/** How long the dialog of the system can take to show after the scan that opens it. */
const DIALOG_MS = 2000;

/** Run `run` once, a moment after an answer to the dialog of the system gives the focus back. */
export function afterAnswer(run: () => void, signal: AbortSignal): void {
  addEventListener(
    "focus",
    () => {
      const timer = setTimeout(run, ANSWER_MS);
      signal.addEventListener("abort", () => {
        clearTimeout(timer);
      });
    },
    { once: true, signal },
  );
}

/** Resolve `false` when no dialog of the system takes the focus within `DIALOG_MS`. The caller must check `signal`. */
export function dialogAnswer(signal: AbortSignal): Promise<boolean> {
  return new Promise((resolve) => {
    const answer = (): void => {
      addEventListener(
        "focus",
        () => {
          setTimeout(() => {
            resolve(true);
          }, ANSWER_MS);
        },
        { once: true, signal },
      );
    };
    if (!document.hasFocus()) {
      answer();
      return;
    }
    const shown = new AbortController();
    const timer = setTimeout(() => {
      shown.abort();
      resolve(false);
    }, DIALOG_MS);
    addEventListener(
      "blur",
      () => {
        clearTimeout(timer);
        answer();
      },
      { once: true, signal: anySignal([signal, shown.signal]) },
    );
  });
}

/** `GET /api/scan`, never tried again in silence: each attempt can make macOS show its local network dialog again. */
export async function scan(): Promise<Found[]> {
  const list = listOf(await request("/api/scan"));
  if (!list.every((item) => isScanned(item))) throw new Failure("unreadable");
  return list.map((record) => found(record, record.configured, true, true));
}

/** A device that the configuration keeps. A blank `name` removes the name. */
export interface Keep {
  id: string;
  sku: string | null;
  name: string;
}

/** `PUT /api/devices`. A new entry gets the SKU and the `lan` mode. */
export async function saveDevices(keep: Keep[], remove: string[]): Promise<void> {
  await send("/api/devices", "PUT", JSON.stringify({ keep, remove }));
}

export function devicePath(id: string, action: string): string {
  return `/api/devices/${encodeURIComponent(id)}/${action}`;
}

/** `POST /api/devices/{id}/identify`: the light turns on, green, at full brightness. */
export async function identify(id: string): Promise<void> {
  await send(devicePath(id, "identify"), "POST", "");
}

/** A room of `rooms.json`. A new room has an empty `id` until the server gives it one. */
export interface Room {
  id: string;
  name: string;
  /** Device IDs. A device can be in more than one room. */
  devices: string[];
  /** The ID of the audio output of the room. Absent: the default output, which such rooms share. */
  audio?: string;
}

function isRoom(value: unknown): value is Room {
  if (typeof value !== "object" || value === null) return false;
  return (
    "id" in value &&
    typeof value.id === "string" &&
    "name" in value &&
    typeof value.name === "string" &&
    "devices" in value &&
    Array.isArray(value.devices) &&
    value.devices.every((id: unknown) => typeof id === "string") &&
    (!("audio" in value) || typeof value.audio === "string")
  );
}

function asRooms(body: unknown): Room[] {
  if (typeof body !== "object" || body === null || !("rooms" in body) || !Array.isArray(body.rooms)) {
    throw new Failure("unreadable");
  }
  const list: unknown[] = body.rooms;
  if (!list.every((item) => isRoom(item))) throw new Failure("unreadable");
  return list;
}

/** `GET /api/rooms`. */
export async function rooms(): Promise<Room[]> {
  return asRooms(await request("/api/rooms"));
}

/** `PUT /api/rooms`: replace every room. The answer gives each new room its `id`. */
export async function saveRooms(list: Room[]): Promise<Room[]> {
  return asRooms(await send("/api/rooms", "PUT", JSON.stringify({ rooms: list })));
}
