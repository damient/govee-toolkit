import { type BackupPart, backupUrl } from "../../core/api.ts";
import { t } from "../../core/i18n.ts";
import { ask } from "../../components/modal/modal.ts";
import { type Part, choices } from "./choices.ts";

const PARTS: readonly Part<BackupPart>[] = [
  { key: "reset.devices", help: "export.devices.help", part: "devices" },
  { key: "export.library", help: "export.library.help", part: "library" },
  { key: "export.live", help: "export.live.help", part: "live" },
  { key: "export.stage", help: "export.stage.help", part: "stage" },
  { key: "export.autopilot", part: "autopilot" },
  { key: "reset.remote", help: "reset.remote.help", part: "remote" },
  { key: "export.settings", help: "export.settings.help", part: "settings" },
];

function two(n: number): string {
  return String(n).padStart(2, "0");
}

/** `govee-toolkit-studio-2026-11-22-1430.zip`, in the local time of `at`. */
function fileName(at: Date): string {
  const day = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
  return `govee-toolkit-studio-${day}-${two(at.getHours())}${two(at.getMinutes())}.zip`;
}

async function choose(): Promise<BackupPart[]> {
  const [content, chosen] = choices(PARTS, true);
  const yes = await ask({
    title: t("export.title"),
    content,
    ready: () => chosen().length > 0,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("settings.data.export"), value: true, primary: true },
    ],
  });
  return yes ? chosen() : [];
}

function download(parts: readonly BackupPart[]): void {
  const link = document.createElement("a");
  link.href = backupUrl(parts);
  link.download = fileName(new Date());
  link.click();
}

/** The file can hold the Wi-Fi password, the API key and the key of remote access. */
export function exportButton(): HTMLButtonElement {
  const node = document.createElement("button");
  node.type = "button";
  node.className = "button";
  node.textContent = t("settings.data.export");
  node.addEventListener("click", () => {
    void choose().then((parts) => {
      if (parts.length > 0) download(parts);
    });
  });
  return node;
}
