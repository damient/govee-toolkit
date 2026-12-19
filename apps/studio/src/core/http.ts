/** `explain` in i18n.ts gives the text. `dreamview`: DreamView holds the lights. */
export type Kind = "offline" | "outdated" | "unreadable" | "refused" | "light" | "dreamview";

export class Failure extends Error {
  readonly kind: Kind;
  /** The `code` of the answer: a word that does not change with the text, for example `access_wrong`. */
  readonly code: string | null;

  /** `detail` is the `error` of the answer, for `refused`, or the message of the light, for `light`. */
  constructor(kind: Kind, detail = "", code: string | null = null) {
    super(detail || kind);
    this.kind = kind;
    this.code = code;
  }
}

function errorOf(body: unknown): string {
  return typeof body === "object" && body !== null && "error" in body ? String(body.error) : "";
}

function codeOf(body: unknown): string | null {
  return typeof body === "object" && body !== null && "code" in body && typeof body.code === "string" ? body.code : null;
}

export const socketUrl = (path: string): string => `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}${path}`;

/** Throws a `Failure` on any error. */
export async function request(path: string, init: RequestInit = {}): Promise<unknown> {
  let response: Response;
  try {
    response = await fetch(path, init);
  } catch {
    throw new Failure("offline");
  }
  // A server older than Studio has no such route, and answers 404 or 405 with no body.
  const missing = response.status === 404 || response.status === 405;
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    if (missing) throw new Failure("outdated");
    throw new Failure(response.ok ? "unreadable" : "refused", response.ok ? "" : `HTTP ${response.status}`);
  }
  const code = codeOf(body);
  // The code changed since this page opened: the boot asks for the new one.
  if (response.status === 401 && code === "access_code") location.reload();
  if (response.status === 409 && code === "dreamview") throw new Failure("dreamview", errorOf(body), code);
  if (response.status === 503 && code === "unreachable") throw new Failure("light", errorOf(body), code);
  if (!response.ok) throw new Failure("refused", errorOf(body) || `HTTP ${response.status}`, code);
  return body;
}

/** The ID of this page. The server puts it in the `client` of the event of a write that the page sends. */
export const CLIENT = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;

/** `headers` go with the two of every write, and a `Content-Type` there replaces `application/json`. */
export function send(path: string, method: string, body: BodyInit, headers: Record<string, string> = {}): Promise<unknown> {
  return request(path, { method, headers: { "Content-Type": "application/json", ...headers, "X-Studio-Client": CLIENT }, body });
}
