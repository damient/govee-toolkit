import { type Wifi, saveWifi, wifi } from "../../core/ble.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { askWifi } from "./wifi-form.ts";
import { button } from "../../components/button/button.ts";
import { t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";

/** Only the computer of the server can change the network. `changed` runs on each state that it shows. `more` goes after the Change button. */
export function wifiControl(local: Promise<boolean>, changed: (state: Wifi) => void = () => {}, more: HTMLElement[] = []): HTMLElement {
  const box = element("span", "wifi-control");
  const name = element("span", "muted");
  const change = button(t("wifi.change"));
  let current: Wifi = { network: null, saved: false };
  const show = (state: Wifi): void => {
    current = state;
    name.textContent = state.network ?? "";
    changed(state);
  };
  change.addEventListener("click", () => {
    void (async () => {
      const asked = await askWifi({ network: current.network });
      if (asked === undefined) return;
      show(await saveWifi({ network: asked.network, password: asked.password }));
      toast({ tone: "success", title: t("wifi.saved") });
    })().catch((failure: unknown) => {
      faultToast(failure);
    });
  });
  const actions = element("span", "wifi-actions");
  actions.append(change, ...more);
  box.append(name, actions);
  wifi().then(show, () => {
    name.textContent = "";
  });
  local.then(
    (here) => {
      change.disabled = !here;
    },
    () => {},
  );
  return box;
}
