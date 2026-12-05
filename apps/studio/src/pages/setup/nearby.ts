import { type Credentials, type Nearby as Light, type Provisioned, identifyNearby, nearby, provision, wifi } from "../../core/ble.ts";
import { alert } from "../../components/alert/alert.ts";
import { askWifi } from "../settings/wifi-form.ts";
import { button } from "../../components/button/button.ts";
import { explain, t } from "../../core/i18n.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { familyIcon } from "../../components/family/family.ts";
import { help } from "../../components/help/help.ts";
import { loading } from "../../components/loading/loading.ts";
import { CHECK, REFRESH, SEARCH, WIFI, icon } from "../../components/icon/icon.ts";
import { iconButton } from "./room.ts";
import { element } from "../../core/dom.ts";

type Scan = { kind: "scanning" } | { kind: "found"; list: Light[] } | { kind: "failed"; failure: unknown };

type Typed = Credentials & { save: boolean };

/** `null` when the user cancels, `undefined` when the server uses the saved network. */
async function credentials(retype: boolean, last: string | null): Promise<Typed | undefined | null> {
  if (!retype && (await wifi()).saved) return undefined;
  return (await askWifi({ network: last, remember: true })) ?? null;
}

function outcome(result: Provisioned): { text: string; done: boolean } {
  if (result.reachable) return { text: t("nearby.reachable"), done: true };
  if (result.joined === "no") return { text: t("nearby.refused"), done: false };
  if (result.lan_control === "manual") return { text: t("nearby.manual"), done: false };
  return { text: t("nearby.unreached"), done: false };
}

function identifyButton(found: Light): HTMLButtonElement {
  const node = iconButton(SEARCH, t("light.identify"));
  node.classList.add("light-find");
  node.addEventListener("click", () => {
    node.disabled = true;
    node.replaceChildren(loading({ size: "s" }));
    identifyNearby(found.endpoint).then(
      () => {
        node.replaceChildren(icon(CHECK));
        setTimeout(() => {
          node.disabled = false;
          node.replaceChildren(icon(SEARCH));
        }, 1500);
      },
      (failure: unknown) => {
        node.disabled = false;
        node.replaceChildren(icon(SEARCH));
        faultToast(failure, found.sku);
      },
    );
  });
  return node;
}

function lightCard(found: Light, joined: () => void): HTMLElement {
  const card = element("article", "light-card nearby-card");
  const top = element("div", "light-top");
  const shape = element("span", "light-icon");
  shape.append(familyIcon(found.family));
  const name = element("div", "nearby-name");
  name.append(element("span", "light-sku", found.sku), help(found.advertised, "i"));
  top.append(shape, name);
  if (found.identify) top.append(identifyButton(found));
  const state = element("p", "nearby-state");
  const connect = button(t("nearby.connect"), { small: true, before: WIFI });
  let retype = false;
  let network: string | null = null;
  connect.addEventListener("click", () => {
    void (async () => {
      const typed = await credentials(retype, network);
      if (typed === null) return;
      network = typed?.network ?? network;
      connect.disabled = true;
      state.className = "nearby-state";
      state.replaceChildren(loading({ size: "s", text: t("nearby.joining") }));
      const result = await provision(found.endpoint, typed);
      const shown = outcome(result);
      retype = result.joined === "no";
      state.classList.toggle("done", shown.done);
      state.replaceChildren(shown.text);
      connect.disabled = shown.done;
      if (shown.done) joined();
    })().catch((failure: unknown) => {
      connect.disabled = false;
      state.className = "nearby-state";
      state.replaceChildren();
      faultToast(failure, found.sku);
    });
  });
  card.append(top, state, connect);
  return card;
}

function body(result: Scan, joined: () => void): HTMLElement {
  if (result.kind === "scanning") return loading({ text: t("nearby.scanning") });
  if (result.kind === "failed") return alert({ tone: "error", title: t("nearby.failed"), body: explain(result.failure), failure: result.failure });
  if (result.kind === "found" && result.list.length === 0) return alert({ tone: "success", title: t("nearby.none") });
  const grid = element("div", "light-grid");
  if (result.kind === "found") for (const found of result.list) grid.append(lightCard(found, joined));
  return grid;
}

export interface Nearby {
  node: HTMLElement;
  /** Starts a new search, unless one runs. */
  search: () => void;
}

/** Lights in Bluetooth range that are not on the network yet. The search starts at once. `joined` runs when a light answers on the network. */
export function nearbyStep(joined: () => void): Nearby {
  const node = element("section", "light-group");
  let result: Scan = { kind: "scanning" };
  const h2 = element("h2", "section-title", t("nearby.title"));
  h2.append(help(t("nearby.help")));
  const again = button(t("setup.again"), { small: true, before: REFRESH });
  const head = element("div", "group-head");
  head.append(h2, again);
  const draw = (): void => {
    again.disabled = result.kind === "scanning";
    node.replaceChildren(head, body(result, joined));
  };
  const search = (): void => {
    if (result.kind === "scanning" && node.childElementCount > 0) return;
    result = { kind: "scanning" };
    draw();
    nearby().then(
      (list) => {
        result = { kind: "found", list };
        draw();
      },
      (failure: unknown) => {
        result = { kind: "failed", failure };
        draw();
      },
    );
  };
  again.addEventListener("click", search);
  search();
  return { node, search };
}
