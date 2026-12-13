// The icon of a scene is a media file of the phone controller: the repository holds none.
// With `MOCK_UPSTREAM` set to the address of a running govee-server, the mock asks that server
// for the icon, through a light of the same model. Without it, an icon answers 404 and Studio draws its own art.

import type { ServerResponse } from "node:http";

const UPSTREAM = process.env["MOCK_UPSTREAM"];

interface Device {
  id: string;
  sku: string;
}

const isDevices = (value: unknown): value is { devices: Device[] } =>
  typeof value === "object" && value !== null && "devices" in value && Array.isArray(value.devices);

/** The ID of one light of each model on the upstream server. */
let upstream: Promise<Map<string, string>> | undefined;

async function models(): Promise<Map<string, string>> {
  const found = new Map<string, string>();
  if (UPSTREAM === undefined) return found;
  try {
    const body: unknown = await (await fetch(new URL("/api/devices", UPSTREAM))).json();
    if (isDevices(body)) for (const device of body.devices) if (!found.has(device.sku)) found.set(device.sku, device.id);
  } catch {
    console.log(`mock: ${UPSTREAM} does not answer, the scenes show no icon`);
  }
  return found;
}

/** Answer the icon of scene `code` for the light of model `sku`. */
export async function icon(response: ServerResponse, sku: string | undefined, code: string): Promise<void> {
  upstream ??= models();
  const id = sku === undefined ? undefined : (await upstream).get(sku);
  if (UPSTREAM !== undefined && id !== undefined) {
    try {
      const answer = await fetch(new URL(`/api/devices/${encodeURIComponent(id)}/scenes/${code}/icon`, UPSTREAM));
      if (answer.ok) {
        response.writeHead(200, { "Content-Type": answer.headers.get("content-type") ?? "image/png", "Cache-Control": "no-store" });
        response.end(Buffer.from(await answer.arrayBuffer()));
        return;
      }
    } catch {
      // The 404 below.
    }
  }
  response.writeHead(404);
  response.end();
}
