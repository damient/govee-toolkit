import { share } from "../../core/api.ts";
import { type Wifi, saveWifi, wifi } from "../../core/ble.ts";
import { button } from "../../components/button/button.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";
import { go, pathOf } from "../../core/router.ts";
import { ARROW } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { type Fields, wifiFields } from "../settings/wifi-form.ts";

/** Fill the fields with the saved network. Only the computer of the server can change it. */
function load(fields: Fields, done: (state: Wifi, local: boolean) => void): void {
  Promise.all([wifi(), share()]).then(
    ([state, shared]) => {
      fields.network.value = state.network ?? "";
      fields.password.placeholder = state.saved ? t("rejoin.password.kept") : "";
      fields.network.disabled = !shared.local;
      fields.password.disabled = !shared.local;
      done(state, shared.local);
    },
    (failure: unknown) => {
      faultToast(failure);
    },
  );
}

/** The saved network in the fields. Continue saves what changed. */
export function networkStep(): HTMLElement {
  const section = element("section", "scan");
  const { form, network, password } = wifiFields(null);
  form.prepend(element("h2", "section-title", t("wifi.title")));
  form.classList.add("rejoin-form");
  const next = button(t("setup.continue"), { primary: true, after: ARROW });
  next.disabled = true;
  let saved: Wifi = { network: null, saved: false };
  let local = false;
  // An empty password keeps the saved one when the name does not change.
  const kept = (): boolean => saved.saved && network.value.trim() === saved.network && password.value === "";
  const check = (): void => {
    next.disabled = network.value.trim() === "" || (!local && !kept());
  };
  form.addEventListener("input", check);
  load({ form, network, password }, (state, here) => {
    saved = state;
    local = here;
    check();
  });
  const submit = (): void => {
    if (next.disabled) return;
    next.disabled = true;
    const save = kept() ? Promise.resolve(saved) : saveWifi({ network: network.value.trim(), password: password.value });
    save.then(
      () => {
        go(pathOf("wifi/lights"));
      },
      (failure: unknown) => {
        faultToast(failure);
        check();
      },
    );
  };
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    submit();
  });
  next.addEventListener("click", submit);
  const row = element("div", "buttons end");
  row.append(next);
  form.append(row);
  section.append(form);
  return section;
}
