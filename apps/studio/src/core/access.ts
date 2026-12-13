import { Failure, request, send } from "./http.ts";

/** `GET /api/access`. */
export interface Access {
  /** The server asks a client on the network for a code. */
  set: boolean;
  /** This client can use the API. */
  granted: boolean;
}

function asAccess(body: unknown): Access {
  if (typeof body !== "object" || body === null) throw new Failure("unreadable");
  if (!("set" in body) || typeof body.set !== "boolean" || !("granted" in body) || typeof body.granted !== "boolean") throw new Failure("unreadable");
  return { set: body.set, granted: body.granted };
}

export async function access(): Promise<Access> {
  return asAccess(await request("/api/access"));
}

/** Throws a `Failure` with the code `access_wrong`, or `access_wait` after too many wrong codes. */
export async function login(code: string): Promise<Access> {
  return asAccess(await send("/api/access/login", "POST", JSON.stringify({ code })));
}

/** `null` removes the code. Every other client must then give the new code. */
export async function setAccess(code: string | null): Promise<Access> {
  return asAccess(await send("/api/access", "PUT", JSON.stringify({ code })));
}
