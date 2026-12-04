import { alert } from "../../components/alert/alert.ts";
import { type Found, type Keep, afterAnswer, devices, saveDevices, scan } from "../../core/api.ts";
import { help } from "../../components/help/help.ts";
import { explain, t } from "../../core/i18n.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { type Draft, lightCard } from "./light.ts";
import { nearbyStep } from "./nearby.ts";
import { loading } from "../../components/loading/loading.ts";
import { notice } from "../../components/notice/notice.ts";
import { button } from "../../components/button/button.ts";
import { go, pathOf } from "../../core/router.ts";
import { ALERT, ARROW, REFRESH, WIFI } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";


type Scan = { kind: "scanning" } | { kind: "found"; list: Found[] } | { kind: "failed"; failure: unknown };

function action(text: string, d: string, run: () => void): HTMLButtonElement {
  const node = button(text, { before: d });
  node.addEventListener("click", run);
  return node;
}

function empty(result: Scan, run: () => void): HTMLElement {
  const fill = element("div", "fill");
  const again = action(t("setup.again"), REFRESH, run);
  fill.append(
    result.kind === "failed"
      ? notice({ icon: ALERT, title: t("setup.failed"), body: explain(result.failure), failure: result.failure, actions: [again] })
      : notice({ icon: WIFI, title: t("setup.none"), body: t("setup.none.body"), actions: [again] }),
  );
  return fill;
}

/** A new scan keeps the drafts. */
function draftOf(drafts: Map<string, Draft>, found: Found): Draft {
  const draft = drafts.get(found.id) ?? { selected: true, name: found.name };
  drafts.set(found.id, draft);
  return draft;
}

function grid(list: Found[], drafts: Map<string, Draft>, checking = false): HTMLElement {
  const node = element("div", "light-grid");
  for (const found of list) node.append(lightCard(found, draftOf(drafts, found), checking));
  return node;
}

function merged(configured: Found[], result: Scan): Found[] {
  if (result.kind !== "found") return configured;
  const answered = new Map(result.list.map((found) => [found.id, found]));
  return configured.map((light) => {
    const seen = answered.get(light.id);
    return { ...light, online: seen !== undefined, sku: light.sku ?? seen?.sku ?? null, family: light.family ?? seen?.family ?? null };
  });
}

function waiting(result: Scan): HTMLElement {
  if (result.kind === "failed") return alert({ tone: "error", title: t("setup.failed"), body: explain(result.failure), failure: result.failure });
  return loading({ text: t("setup.scanning") });
}

function newTitle(count: number): string {
  if (count === 0) return t("setup.new");
  return t(count === 1 ? "setup.new.one" : "setup.new.other", { count: String(count) });
}

function fresh(list: Found[], drafts: Map<string, Draft>, result: Scan, again: HTMLButtonElement): HTMLElement {
  const count = list.length;
  const h2 = element("h2", "section-title", newTitle(count));
  h2.append(help(t("setup.help")));
  const head = element("div", "group-head");
  head.append(h2, again);
  const section = element("section", "light-group");
  if (result.kind !== "found") section.append(head, waiting(result));
  else if (count > 0) section.append(head, grid(list, drafts));
  else section.append(head, alert({ tone: "success", title: t("setup.new.none"), body: t("setup.new.none.body") }));
  return section;
}

function known(list: Found[], drafts: Map<string, Draft>, checking: boolean): HTMLElement {
  const count = list.length;
  const section = element("section", "light-group");
  section.append(element("h2", "section-title", t(count === 1 ? "setup.known.one" : "setup.known.other", { count: String(count) })), grid(list, drafts, checking));
  return section;
}

/** The configuration loses each light that is not selected. */
function save(list: Found[], drafts: Map<string, Draft>): Promise<void> {
  const keep: Keep[] = [];
  const remove: string[] = [];
  for (const found of list) {
    const draft = draftOf(drafts, found);
    if (draft.selected) keep.push({ id: found.id, sku: found.sku, name: draft.name ?? "" });
    else if (found.configured) remove.push(found.id);
  }
  return saveDevices(keep, remove);
}

function actions(list: Found[], drafts: Map<string, Draft>): HTMLElement {
  const next = button(t("setup.continue"), { primary: true, after: ARROW });
  next.addEventListener("click", () => {
    next.disabled = true;
    save(list, drafts).then(
      () => {
        go(pathOf("setup/rooms"));
      },
      (failure: unknown) => {
        next.disabled = false;
        faultToast(failure);
      },
    );
  });
  const row = element("div", "buttons end");
  row.append(next);
  return row;
}

/** A failed or empty scan can come from the local network dialog: it runs again once when the focus comes back. */
function scanner(section: HTMLElement, show: (result: Scan) => void): () => void {
  let pending = new AbortController();
  const run = (): void => {
    pending.abort();
    pending = new AbortController();
    const { signal } = pending;
    show({ kind: "scanning" });
    scan().then(
      (list) => {
        show({ kind: "found", list });
        if (list.length === 0) afterAnswer(again, signal);
      },
      (failure: unknown) => {
        show({ kind: "failed", failure });
        afterAnswer(again, signal);
      },
    );
  };
  const again = (): void => {
    if (section.isConnected) run();
  };
  return run;
}

/** The lights of the configuration at once, and the scan in the background. */
export function findStep(): HTMLElement {
  const section = element("section", "scan");
  section.setAttribute("aria-live", "polite");
  const drafts = new Map<string, Draft>();
  let configured: Found[] | null = null;
  let result: Scan = { kind: "scanning" };
  // Built once: a new `lan` scan keeps what the Bluetooth section found.
  const bluetooth = nearbyStep(() => {
    rescan();
  });
  const draw = (): void => {
    if (configured === null) return;
    const mine = merged(configured, result);
    const added = result.kind === "found" ? result.list.filter((found) => !found.configured) : [];
    if (mine.length === 0 && added.length === 0) {
      section.replaceChildren(bluetooth.node, result.kind === "scanning" ? loading({ block: true, text: t("setup.scanning") }) : empty(result, rescan));
      return;
    }
    const again = action(t("setup.again"), REFRESH, rescan);
    again.classList.add("xs");
    again.disabled = result.kind === "scanning";
    const parts = [fresh(added, drafts, result, again)];
    if (mine.length > 0) parts.push(known(mine, drafts, result.kind === "scanning"));
    section.replaceChildren(bluetooth.node, ...parts, actions([...mine, ...added], drafts));
  };
  const rescan = scanner(section, (next) => {
    result = next;
    draw();
  });
  function start(): void {
    section.replaceChildren(loading({ block: true, text: t("setup.loading") }));
    devices().then(
      (list) => {
        configured = list;
        draw();
      },
      (failure: unknown) => {
        section.replaceChildren(empty({ kind: "failed", failure }, start));
      },
    );
  }
  start();
  rescan();
  return section;
}
