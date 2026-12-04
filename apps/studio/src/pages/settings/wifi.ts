import { type Wifi, forgetWifi, saveWifi, wifi } from "../../core/ble.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { askWifi } from "./wifi-form.ts";
import { button } from "../../components/button/button.ts";
import { t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";

/** The saved network and its buttons. Only the computer of the server can change them. */
export function wifiControl(local: Promise<boolean>): HTMLElement {
  const box = element("span", "wifi-control");
  const name = element("span", "muted");
  const change = button(t("wifi.change"), { small: true });
  const forget = button(t("wifi.forget"), { small: true });
  let current: Wifi = { network: null, saved: false };
  const show = (state: Wifi): void => {
    current = state;
    name.textContent = state.network ?? t("wifi.none");
    forget.hidden = !state.saved;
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
  forget.addEventListener("click", () => {
    forgetWifi().then(
      () => {
        show({ network: null, saved: false });
      },
      (failure: unknown) => {
        faultToast(failure);
      },
    );
  });
  box.append(name, change, forget);
  wifi().then(show, () => {
    name.textContent = "";
  });
  local.then(
    (here) => {
      change.disabled = !here;
      forget.disabled = !here;
    },
    () => {},
  );
  return box;
}
