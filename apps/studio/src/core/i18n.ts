import en from "../assets/locales/en.json" with { type: "json" };
import { Failure } from "./http.ts";
import { prefs } from "./prefs.ts";

/** English is the reference: a key exists when `locales/en.json` has it. */
export type Key = keyof typeof en;

/** Each code needs a file `locales/<code>.json`. */
export const LANGUAGES = ["en", "fr", "de", "es", "it", "nl", "pl", "el"] as const;
export type Language = (typeof LANGUAGES)[number];

/** The name of each language, in that language. */
export const NAMES: Record<Language, string> = {
  en: "English",
  fr: "Français",
  de: "Deutsch",
  es: "Español",
  it: "Italiano",
  nl: "Nederlands",
  pl: "Polski",
  el: "Ελληνικά",
};

// The bundled English text stays until a file loads, so that an error can show.
let strings: Record<string, string> = en;

/** The text of `key`, with each `{name}` replaced by `vars[name]`. A missing key falls back to English. */
export function t(key: Key, vars: Record<string, string> = {}): string {
  const text = strings[key] ?? en[key];
  return text.replaceAll(/\{(\w+)\}/gu, (match, name: string) => vars[name] ?? match);
}

function isLanguage(code: string): code is Language {
  return LANGUAGES.some((item) => item === code);
}

/** The first tag of `navigator.languages` whose primary subtag has a file: `fr-CA` gives `fr`. */
function system(): Language | undefined {
  for (const tag of navigator.languages) {
    const code = tag.toLowerCase().split("-")[0] ?? "";
    if (isLanguage(code)) return code;
  }
  return undefined;
}

export function language(): Language {
  const picked = prefs().language;
  if (picked !== null && isLanguage(picked)) return picked;
  return system() ?? "en";
}

/** The texts of the file that are not empty. A file that does not load gives none. */
async function fetchStrings(code: Language): Promise<Record<string, string> | null> {
  try {
    const response = await fetch(`/locales/${code}.json`, { cache: "no-store" });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const data: unknown = await response.json();
    if (typeof data !== "object" || data === null) throw new Error("not an object");
    const entries = Object.entries(data).filter((entry): entry is [string, string] => typeof entry[1] === "string" && entry[1] !== "");
    return Object.fromEntries(entries);
  } catch (error) {
    console.warn(`locales/${code}.json: ${String(error)}, the English text shows`);
    return null;
  }
}

/**
 * The file is fetched each time, so that a change shows without a rebuild. Does not fail: a missing file, key or text
 * shows in English.
 */
export async function load(code: Language): Promise<void> {
  const loaded = await fetchStrings(code);
  strings = loaded ?? en;
  document.documentElement.lang = loaded === null ? "en" : code;
}

function isKey(value: string | undefined): value is Key {
  return value !== undefined && value in en;
}

/** Fill `data-i18n` (the text) and `data-i18n-label` (`aria-label`) under `root`. */
export function translate(root: ParentNode = document): void {
  for (const element of root.querySelectorAll<HTMLElement>("[data-i18n]")) {
    const key = element.dataset["i18n"];
    if (isKey(key)) element.textContent = t(key);
  }
  for (const element of root.querySelectorAll<HTMLElement>("[data-i18n-label]")) {
    const key = element.dataset["i18nLabel"];
    if (isKey(key)) element.setAttribute("aria-label", t(key));
  }
}

/** The codes of `/api/trace/*` and of the decode of a photo. */
const TRACE: Partial<Record<string, Key>> = {
  trace_no_stream: "error.trace.no_stream",
  trace_photo_read: "error.trace.photo_read",
};

/** A plain sentence for the user about `error`. A string is one already. `detail` gives the technical text. */
export function explain(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Failure && error.code === "port_forbidden") return t("error.port");
  if (error instanceof Failure && error.code === "no_radio") return t("error.radio");
  const trace = error instanceof Failure ? TRACE[error.code ?? ""] : undefined;
  if (trace) return t(trace);
  return error instanceof Failure ? t(`error.${error.kind}`) : t("error.other");
}

/** The technical text of `error`, for "More details". Empty when the plain sentence says it all. */
export function detail(error: unknown): string {
  if (typeof error === "string") return "";
  if (error instanceof Failure) return error.kind === "refused" || error.kind === "light" ? error.message : "";
  return error instanceof Error ? error.message : String(error);
}

/** `key` with the first `n`, from `from` up, that gives a name out of `taken`. The key takes `{n}`. */
export function freeName(key: Key, taken: Iterable<string>, from = 1): string {
  const names = new Set(taken);
  let n = from;
  while (names.has(t(key, { n: String(n) }))) n += 1;
  return t(key, { n: String(n) });
}
