import "./wifi-form.css";
import { type Credentials } from "../../core/ble.ts";
import { ask } from "../../components/modal/modal.ts";
import { help } from "../../components/help/help.ts";
import { t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";
import { WIFI } from "../../components/icon/icon.ts";

export interface Asked extends Credentials {
  save: boolean;
}

interface Options {
  /** The network to show in the field. */
  network?: string | null;
  /** Offer to keep the network for the next lights. The main button then says Connect, else Save. */
  remember?: boolean;
}

function field(label: string, input: HTMLInputElement, hint?: string): HTMLLabelElement {
  const node = element("label", "field");
  const name = element("span", "field-label", label);
  if (hint !== undefined) name.append(help(hint));
  node.append(name, input);
  return node;
}

export interface Fields {
  form: HTMLFormElement;
  network: HTMLInputElement;
  password: HTMLInputElement;
}

/** The form with the network and the password. */
export function wifiFields(value: string | null): Fields {
  const form = element("form", "wifi-form");
  const network = element("input", "");
  network.required = true;
  network.maxLength = 32;
  network.autocomplete = "off";
  network.value = value ?? "";
  const password = element("input", "");
  password.type = "password";
  password.maxLength = 63;
  password.autocomplete = "off";
  form.append(field(t("wifi.network"), network, t("wifi.network.help")), field(t("wifi.password"), password, t("wifi.password.help")));
  return { form, network, password };
}

/** `undefined` when the user cancels. An empty password joins an open network. */
export async function askWifi(options: Options = {}): Promise<Asked | undefined> {
  const { form, network, password } = wifiFields(options.network ?? null);
  const keep = element("input", "");
  keep.type = "checkbox";
  keep.checked = true;
  if (options.remember === true) {
    const label = element("label", "check");
    label.append(keep, t("wifi.remember"));
    form.append(label);
  }
  // The modal checks `ready` on `change`, which a text field fires only on blur.
  form.addEventListener("input", () => {
    form.dispatchEvent(new Event("change"));
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
  });
  queueMicrotask(() => {
    (network.value === "" ? network : password).focus();
  });
  const yes = await ask({
    icon: WIFI,
    title: t("wifi.title"),
    content: form,
    ready: () => network.value.trim() !== "",
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t(options.remember === true ? "wifi.confirm" : "wifi.save"), value: true, primary: true },
    ],
  });
  if (!yes) return undefined;
  return { network: network.value.trim(), password: password.value, save: options.remember !== true || keep.checked };
}
