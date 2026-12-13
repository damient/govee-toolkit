import { type ResetChoice, reset } from "../../core/api.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { type Part, choices } from "./choices.ts";
import { ask } from "../../components/modal/modal.ts";

const PARTS: readonly Part<keyof ResetChoice>[] = [
  { key: "reset.prefs", help: "reset.prefs.help", part: "prefs" },
  { key: "reset.devices", help: "reset.devices.help", part: "devices" },
  { key: "reset.presets", part: "presets" },
  { key: "reset.wifi", help: "reset.wifi.help", part: "wifi" },
  { key: "reset.remote", help: "reset.remote.help", part: "remote" },
];

function some(choice: ResetChoice): boolean {
  return Object.values(choice).some(Boolean);
}

function choiceOf(parts: readonly (keyof ResetChoice)[]): ResetChoice {
  const choice: ResetChoice = { prefs: false, devices: false, presets: false, wifi: false, remote: false };
  for (const part of parts) choice[part] = true;
  return choice;
}

async function choose(): Promise<ResetChoice | undefined> {
  const [content, checked] = choices(PARTS);
  const chosen = (): ResetChoice => choiceOf(checked());
  const yes = await ask({
    title: t("reset.title"),
    content,
    ready: () => some(chosen()),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("reset.confirm"), value: true, primary: true },
    ],
  });
  return yes && some(chosen()) ? chosen() : undefined;
}

function confirm(choice: ResetChoice): Promise<boolean> {
  const list = document.createElement("ul");
  list.className = "summary";
  for (const { key, part } of PARTS) {
    if (!choice[part]) continue;
    const item = document.createElement("li");
    item.textContent = t(key);
    list.append(item);
  }
  return ask({
    title: t("reset.sure.title"),
    body: t("reset.sure.body"),
    content: list,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("reset.confirm"), value: true, primary: true },
    ],
  });
}

export function resetButton(): HTMLButtonElement {
  const node = document.createElement("button");
  node.type = "button";
  node.className = "button";
  node.textContent = t("settings.reset.choose");
  node.addEventListener("click", () => {
    void (async () => {
      const choice = await choose();
      if (!choice || !(await confirm(choice))) return;
      node.disabled = true;
      await reset(choice);
      location.reload();
    })().catch((failure: unknown) => {
      node.disabled = false;
      faultToast(failure);
    });
  });
  return node;
}
