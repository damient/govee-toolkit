import "./update.css";
import { type Update, check, running } from "../core/update.ts";
import { language, t } from "../core/i18n.ts";
import { alert } from "../components/alert/alert.ts";
import { ask } from "../components/modal/modal.ts";
import { CHECK as TICK } from "../components/icon/icon.ts";

/** The desktop app sends it from the menu of the app. */
export const CHECK = "studio:update";

const DOWNLOAD = "https://github.com/damient/govee-toolkit/releases/download/desktop-latest/";
const FILES: Partial<Record<string, string>> = {
  macos: "Govee-Toolkit-Studio-macOS.dmg",
  windows: "Govee-Toolkit-Studio-Windows-setup.exe",
};
const COMMAND = "cargo install govee-toolkit-server";

function site(): string {
  const code = language();
  return `https://gvetk.com/${code === "en" ? "" : `${code}/`}studio/`;
}

/** The desktop app opens a new window in the system browser. */
function open(url: string): void {
  window.open(url, "_blank", "noopener");
}

function command(): HTMLElement {
  const pre = document.createElement("pre");
  pre.className = "update-command";
  const code = document.createElement("code");
  code.textContent = COMMAND;
  pre.append(code);
  return pre;
}

/** The installer for the system of the server, or the site for another system. */
function downloadUrl(update: Update): string {
  const file = FILES[update.os];
  return file === undefined ? site() : DOWNLOAD + file;
}

/** Show the newer release, with the download for this system or the command for govee-server. */
export async function offer(update: Update): Promise<void> {
  const title = t("update.new.title", { version: update.latest });
  if (!update.desktop) {
    await ask({
      title,
      body: t("update.new.server", { current: update.current }),
      content: command(),
      actions: [{ label: t("modal.close"), value: false }],
    });
    return;
  }
  const download = await ask({
    title,
    body: t("update.new.desktop", { current: update.current }),
    actions: [
      { label: t("modal.close"), value: false },
      { label: t("update.download"), value: true, primary: true },
    ],
  });
  if (download) open(downloadUrl(update));
}

/** Ask now, and answer in a modal: the newer release, the latest version already, or a failure. */
export async function checkNow(): Promise<void> {
  const current = running()?.current ?? "?";
  let update: Update | null;
  try {
    update = await check();
  } catch {
    const visit = await ask({
      title: t("update.failed.title"),
      body: t("update.failed.body"),
      actions: [
        { label: t("modal.close"), value: false },
        { label: t("update.site"), value: true, primary: true },
      ],
    });
    if (visit) open(site());
    return;
  }
  if (update) {
    await offer(update);
    return;
  }
  await ask({
    icon: TICK,
    title: t("update.latest.title"),
    body: t("update.latest.body", { current }),
    actions: [{ label: t("modal.close"), value: false }],
  });
}

/** The line of Home that tells of a newer release. */
export function updateAlert(update: Update): HTMLElement {
  const more = document.createElement("button");
  more.type = "button";
  more.className = "button xs";
  more.textContent = t("update.download");
  // govee-server has no file to download: the modal gives the command.
  more.addEventListener("click", () => {
    if (update.desktop) open(downloadUrl(update));
    else void offer(update);
  });
  const node = alert({ tone: "info", title: t("update.alert", { version: update.latest }), actions: [more] });
  node.classList.add("update-alert");
  return node;
}
