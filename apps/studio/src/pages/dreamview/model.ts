import { type Settings, saveSettings } from "../../core/dreamview.ts";
import { Failure } from "../../core/http.ts";
import { element } from "../../core/dom.ts";
import { more } from "../../components/fault/fault.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { BROWSER, browserScreen } from "../../core/screen-share.ts";

/** A slider sends a value at each step: one save after the last one. */
const SAVE_MS = 400;

const errors = new Map<string, HTMLElement>();

let settings: Settings | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let saving: Promise<void> = Promise.resolve();

/** The page reads the settings before it draws a field. */
export function model(): Settings {
  if (settings === null) throw new Error("DreamView settings are not loaded");
  return settings;
}

/** A browser screen saved in the web version becomes the default screen in the desktop app. */
export function setModel(next: Settings): void {
  settings = next;
  errors.clear();
  if (next.screen.display === BROWSER && !browserScreen()) {
    next.screen.display = null;
    changed();
  }
}

/** `name` is the last part of the path of the field, as `fps` or `cols`. */
export function errorLine(name: string): HTMLElement {
  const line = element("p", "dreamview-error");
  line.hidden = true;
  line.setAttribute("role", "alert");
  errors.set(name, line);
  return line;
}

function clearErrors(): void {
  for (const line of errors.values()) line.hidden = true;
}

function refused(failure: unknown): void {
  if (failure instanceof Failure && failure.kind === "refused") {
    const message = failure.message;
    // The longest name that the message holds: `cols` wins over a shorter name inside it.
    let name: string | undefined;
    for (const item of errors.keys()) {
      if (new RegExp(`\\b${item}\\b`, "u").test(message) && (name === undefined || item.length > name.length))
        name = item;
    }
    const line = name === undefined ? undefined : errors.get(name);
    if (line !== undefined && line.isConnected) {
      line.replaceChildren(t("dreamview.field.refused"));
      const link = more(failure);
      if (link) line.append(" ", link);
      line.hidden = false;
      return;
    }
  }
  faultToast(failure, t("dreamview.save.failed"));
}

function write(): void {
  const next = settings;
  if (next === null) return;
  saving = saving.then(() =>
    saveSettings(next).then(
      () => {
        clearErrors();
      },
      (failure: unknown) => {
        refused(failure);
      },
    ),
  );
}

/** A save waits for the one before it. */
export function changed(): void {
  clearTimeout(timer);
  timer = setTimeout(write, SAVE_MS);
}

/** Save at once: a start reads the settings that the server holds. */
export async function flush(): Promise<void> {
  if (timer !== undefined) {
    clearTimeout(timer);
    timer = undefined;
    write();
  }
  await saving;
}
