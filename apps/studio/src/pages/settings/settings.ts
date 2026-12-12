import "./settings.css";
import { backup } from "./data.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { type Key, LANGUAGES, type Language, NAMES, language, t } from "../../core/i18n.ts";
import { go, pathOf } from "../../core/router.ts";
import { share } from "../../core/api.ts";
import { element } from "../../core/dom.ts";
import { server } from "../../core/prefs.ts";
import { resetButton } from "./reset.ts";
import { seg } from "../../components/seg/seg.ts";
import { title } from "../../components/title/title.ts";
import { contactLine, statsRow } from "./stats.ts";
import { wifiControl } from "./wifi.ts";
import { THEMES, type Theme, setTheme, theme } from "../../core/theme.ts";
import { VERSION } from "../../core/version.ts";
import { checkNow } from "../../shell/update.ts";
import { welcome } from "../../shell/welcome.ts";

/** Five clicks on the version line, each one this soon after the last, show the welcome again. */
const CLICKS = 5;
const CLICK_MS = 500;

function secret(line: HTMLElement): void {
  let count = 0;
  let last = 0;
  // A double or triple click selects the text: the clicks only count.
  line.addEventListener("mousedown", (event) => {
    if (event.detail > 1) event.preventDefault();
  });
  line.addEventListener("click", () => {
    const now = Date.now();
    count = now - last < CLICK_MS ? count + 1 : 1;
    last = now;
    if (count < CLICKS) return;
    count = 0;
    void welcome().then((path) => {
      go(path);
    });
  });
}

const THEME_LABELS: Record<Theme, Key> = {
  dark: "settings.theme.dark",
  light: "settings.theme.light",
  auto: "settings.theme.auto",
};

function row(name: Key, control: HTMLElement): HTMLLIElement {
  const li = document.createElement("li");
  const title = document.createElement("span");
  title.className = "grow";
  title.textContent = t(name);
  li.append(title, control);
  return li;
}

function card(...rows: HTMLLIElement[]): HTMLUListElement {
  const list = document.createElement("ul");
  list.className = "list";
  list.append(...rows);
  return list;
}

function themes(): HTMLElement {
  return seg<Theme>({
    label: t("settings.theme"),
    choices: THEMES.map((value) => ({ value, label: t(THEME_LABELS[value]) })),
    value: theme(),
    change: (value) => {
      setTheme(value).catch((failure: unknown) => {
        faultToast(failure);
      });
    },
  }).node;
}

function languages(change: (code: Language) => void): HTMLElement {
  const select = document.createElement("select");
  select.setAttribute("aria-label", t("settings.language"));
  for (const code of LANGUAGES) select.add(new Option(NAMES[code], code, false, code === language()));
  select.addEventListener("change", () => {
    const code = LANGUAGES.find((item) => item === select.value);
    if (code) change(code);
  });
  return select;
}

function checkButton(): HTMLButtonElement {
  const node = element("button", "button", t("settings.update.check"));
  node.type = "button";
  node.addEventListener("click", () => {
    node.disabled = true;
    void checkNow().finally(() => {
      node.disabled = false;
    });
  });
  return node;
}

function link(page: string, text: Key): HTMLAnchorElement {
  const node = document.createElement("a");
  node.className = "button";
  node.href = pathOf(page);
  node.textContent = t(text);
  return node;
}

function wifiRow(local: Promise<boolean>): HTMLLIElement {
  return row("settings.wifi", wifiControl(local, undefined, [link("wifi", "settings.wifi.update")]));
}

/** `change` applies a new language. */
export function settings(view: HTMLElement, change: (code: Language) => void): void {
  const note = document.createElement("p");
  note.className = "settings-note";
  const local = share().then((state) => state.local);
  const lights = card(
    row("settings.setup", link("setup", "settings.setup.open")),
    wifiRow(local),
  );
  const look = card(row("settings.theme", themes()), row("settings.language", languages(change)));
  const data = card(row("settings.data", backup(note, local)), row("settings.reset", resetButton(local)));
  const line = document.createElement("p");
  line.className = "settings-versions";
  const facts = server();
  line.textContent = t("settings.versions", { studio: VERSION, server: facts?.version ?? "?", sdk: facts?.sdk ?? "?" });
  secret(line);
  const update = card(row("settings.update", checkButton()), statsRow(local));
  view.append(title({ text: t("nav.settings"), page: "settings" }), lights, look, update, data, note, contactLine(), line);
}
