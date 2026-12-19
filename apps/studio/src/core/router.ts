// govee-server answers `index.html` for a path with no dot, so a reload keeps the page.

export function pathOf(id: string): string {
  return id === "home" ? "/" : `/${id}`;
}

export function currentId(): string {
  return location.pathname.replaceAll(/^\/+|\/+$/gu, "") || "home";
}

let changed = (): void => {};
let leave: (() => Promise<boolean>) | null = null;
/** The path that the page shows. The back and forward buttons change the address before the guard answers. */
let here = location.pathname + location.search;

const where = (): string => location.pathname + location.search;

/** Ask `confirm` before the page goes to another path, until `signal` aborts. A `false` answer keeps the page. */
export function guard(confirm: () => Promise<boolean>, signal: AbortSignal): void {
  leave = confirm;
  signal.addEventListener("abort", () => {
    if (leave === confirm) leave = null;
  });
}

function allowed(path: string): Promise<boolean> {
  if (leave === null || path === here) return Promise.resolve(true);
  return leave();
}

function show(): void {
  here = where();
  changed();
}

/** The part of the address under `/<base>/`, or `null` on `/<base>`. */
export function partOfPath(base: string): string | null {
  const part = new RegExp(`^/${base}/([^/]+)/?$`, "u").exec(location.pathname)?.[1];
  if (part === undefined) return null;
  try {
    return decodeURIComponent(part);
  } catch {
    return null;
  }
}

/** `replace` changes the current entry of the history. `force` skips the guard: use it when nothing is left to save. */
export function go(path: string, replace = false, force = false): void {
  void (force ? Promise.resolve(true) : allowed(path)).then((yes) => {
    if (!yes) return;
    if (replace) history.replaceState(null, "", path);
    else if (path !== where()) history.pushState(null, "", path);
    show();
  });
}

/** The value of `name` in the query of the address, or `null`. */
export function queryOf(name: string): string | null {
  return new URLSearchParams(location.search).get(name);
}

/** Set `name` in the query of the current entry of the history, and draw nothing. `null` deletes it. */
export function setQuery(name: string, value: string | null): void {
  const query = new URLSearchParams(location.search);
  if (value === null) query.delete(name);
  else query.set(name, value);
  const search = query.toString();
  history.replaceState(null, "", location.pathname + (search === "" ? "" : `?${search}`));
  here = where();
}

/** The link of `event` when Studio shows its page: same origin, no API, no new tab, no download. */
function internal(event: MouseEvent): URL | null {
  if (event.defaultPrevented || event.button !== 0) return null;
  if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return null;
  if (!(event.target instanceof Element)) return null;
  const link = event.target.closest("a");
  if (link === null || !link.hasAttribute("href") || link.target !== "" || link.hasAttribute("download")) return null;
  const url = new URL(link.href);
  if (url.origin !== location.origin || url.pathname === "/api" || url.pathname.startsWith("/api/")) return null;
  return url;
}

/** Route the links of the page, and the back and forward buttons. `change` draws the page at the new path. */
export function listen(change: () => void): void {
  changed = change;
  addEventListener("popstate", () => {
    void allowed(where()).then((yes) => {
      if (yes) show();
      else history.pushState(null, "", here);
    });
  });
  document.addEventListener("click", (event) => {
    const url = internal(event);
    if (!url) return;
    event.preventDefault();
    go(url.pathname + url.search);
  });
}
