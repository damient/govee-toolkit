// Audience count without a cookie. The contract of the endpoint is in the
// repository of the stats server (API.md). A failed send stays silent.

const HOST = "gvetk.com";
const ENDPOINT = "https://sts.gvetk.com/v1/e";
const KEY = "stats";
// After this time without an event, the visit is a new session.
const IDLE_MS = 10 * 60 * 1000;

type Kind = "view" | "focus";
type Session = { id: string; last: number };

// The copy that a browser which refuses localStorage keeps for the page.
let memory: Session | undefined;

function read(): Session | undefined {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? "null");
    if (typeof value !== "object" || value === null) return undefined;
    const id: unknown = Reflect.get(value, "id");
    const last: unknown = Reflect.get(value, "last");
    return typeof id === "string" && typeof last === "number" ? { id, last } : undefined;
  } catch {
    return memory;
  }
}

function sid(now: number): string {
  const current = read();
  const session = current && now - current.last < IDLE_MS ? { id: current.id, last: now } : { id: crypto.randomUUID(), last: now };
  memory = session;
  try {
    localStorage.setItem(KEY, JSON.stringify(session));
  } catch {
    // The copy in memory carries the session for this page.
  }
  return session.id;
}

// The host of an external referrer, or undefined.
function referrer(): string | undefined {
  try {
    const host = new URL(document.referrer).hostname;
    return host && host !== location.hostname ? host : undefined;
  } catch {
    return undefined;
  }
}

function send(k: Kind): void {
  try {
    const now = Date.now();
    const event: Record<string, unknown> = { sid: sid(now), t: now, k, p: location.pathname, lang: document.documentElement.lang };
    const ref = k === "view" ? referrer() : undefined;
    if (ref !== undefined) event.ref = ref;
    const body = JSON.stringify({ app: "site", sent_at: now, ctx: { wd: navigator.webdriver }, events: [event] });
    const blob = new Blob([body], { type: "text/plain" });
    if (navigator.sendBeacon?.(ENDPOINT, blob)) return;
    fetch(ENDPOINT, { method: "POST", body: blob, keepalive: true }).catch(() => {});
  } catch {
    // A count that fails must not touch the page.
  }
}

/** Sends `view` once, and `focus` each time the tab shows again after it was hidden. Only on `HOST`. */
export function stats(): void {
  if (location.hostname !== HOST) return;
  send("view");
  let hidden = document.visibilityState === "hidden";
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") hidden = true;
    else if (hidden) {
      hidden = false;
      send("focus");
    }
  });
}
