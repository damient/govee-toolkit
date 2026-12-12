// `/api/dreamview/sources` and `/api/dreamview/permissions`: what the computer of the server can capture.

import { fieldsOf, numberOr, oneOf, stringOr } from "./dreamview.ts";
import { Failure, request, send } from "./http.ts";

export interface Display {
  id: string;
  name: string;
  width: number;
  height: number;
  primary: boolean;
}

export interface Device {
  id: string;
  name: string;
  default: boolean;
}

export interface Sources {
  displays: Display[];
  /** The system audio of each output device. */
  outputs: Device[];
  /** The microphones. */
  inputs: Device[];
  /** Why the server could not list a kind. */
  faults: Partial<Record<"displays" | "outputs" | "inputs", string>>;
}

function readDisplay(value: unknown): Display | null {
  const field = fieldsOf(value);
  if (field === null || typeof field("id") !== "string") return null;
  const id = String(field("id"));
  return {
    id,
    name: stringOr(field("name"), null) ?? id,
    width: numberOr(field("width"), 0),
    height: numberOr(field("height"), 0),
    primary: field("primary") === true,
  };
}

function readDevice(value: unknown): Device | null {
  const field = fieldsOf(value);
  if (field === null || typeof field("id") !== "string") return null;
  const id = String(field("id"));
  return { id, name: stringOr(field("name"), null) ?? id, default: field("default") === true };
}

const list = <T>(value: unknown, read: (item: unknown) => T | null): T[] =>
  Array.isArray(value) ? value.flatMap((item: unknown) => read(item) ?? []) : [];

/** `GET /api/dreamview/sources`. */
export async function sources(): Promise<Sources> {
  const field = fieldsOf(await request("/api/dreamview/sources"));
  if (field === null) throw new Failure("unreadable");
  const faults = fieldsOf(field("faults"));
  const found: Sources["faults"] = {};
  for (const kind of ["displays", "outputs", "inputs"] as const) {
    const text = faults?.(kind);
    if (typeof text === "string") found[kind] = text;
  }
  return {
    displays: list(field("displays"), readDisplay),
    outputs: list(field("outputs"), readDevice),
    inputs: list(field("inputs"), readDevice),
    faults: found,
  };
}

export type Access = "granted" | "denied" | "undetermined" | "not_required";
export type Permission = "screen" | "microphone" | "system_audio";
export type Permissions = Record<Permission, Access>;

const ACCESS = ["granted", "denied", "undetermined", "not_required"] as const;

function asPermissions(body: unknown): Permissions {
  const field = fieldsOf(body);
  if (field === null) throw new Failure("unreadable");
  const read = (key: Permission): Access => oneOf(field(key), ACCESS, "not_required");
  return { screen: read("screen"), microphone: read("microphone"), system_audio: read("system_audio") };
}

/** `GET /api/dreamview/permissions`. */
export async function permissions(): Promise<Permissions> {
  return asPermissions(await request("/api/dreamview/permissions"));
}

/** `POST /api/dreamview/permissions/request`. It answers after the user answers the dialog of the system. */
export async function ask(kind: Permission): Promise<Permissions> {
  return asPermissions(await send("/api/dreamview/permissions/request", "POST", JSON.stringify({ kind })));
}
