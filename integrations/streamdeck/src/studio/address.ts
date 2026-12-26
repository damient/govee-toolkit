/** The desktop app of Studio, then `govee-server`, on this computer. */
const LOCAL = ["http://127.0.0.1:4090", "http://127.0.0.1:4080"];
const SERVER_PORT = "4080";

/** The origin of an address that a user typed. `null` when it is not one. */
export function originOf(typed: string): string | null {
  const address = typed.trim();
  const url = URL.parse(/^https?:\/\//iu.test(address) ? address : `http://${address}`);
  if (address === "" || url === null || url.hostname === "") return null;
  // `URL` drops a port that is the default of the scheme, so read the typed one.
  const typedPort = /:\d+(?:\/|$)/u.test(address.replace(/^https?:\/\//iu, ""));
  if (url.protocol === "http:" && !typedPort) url.port = SERVER_PORT;
  return url.origin;
}

/** The origins to try, in order. An empty address means this computer. */
export function candidates(address: string): string[] {
  if (address.trim() === "") return LOCAL;
  const origin = originOf(address);
  return origin === null ? [] : [origin];
}
