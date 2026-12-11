import "./mobile.css";
import { type Share, setShare, share } from "../../core/api.ts";
import { alert } from "../../components/alert/alert.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { explain, t } from "../../core/i18n.ts";
import { qr } from "../../core/qr.ts";
import { CHECK, MOBILE, icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { title } from "../../components/title/title.ts";

const COPY = "M8 10a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2zM16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2";

function tile(state: Share): HTMLElement {
  const box = element("div", "qr-tile");
  if (state.url === null) {
    box.classList.add("off");
    box.append(icon(MOBILE));
    return box;
  }
  const code = qr(state.url);
  code.setAttribute("aria-label", state.url);
  box.append(code);
  return box;
}

function address(url: string): HTMLElement {
  const row = element("div", "share-url");
  const link = element("a", "", url.replace(/\/$/u, ""));
  link.href = url;
  link.target = "_blank";
  link.rel = "noopener";
  const copy = element("button", "icon-button");
  copy.type = "button";
  copy.title = t("mobile.copy");
  copy.setAttribute("aria-label", t("mobile.copy"));
  copy.append(icon(COPY));
  copy.addEventListener("click", () => {
    void navigator.clipboard.writeText(url).then(() => {
      copy.replaceChildren(icon(CHECK));
      copy.title = t("mobile.copied");
      setTimeout(() => {
        copy.replaceChildren(icon(COPY));
        copy.title = t("mobile.copy");
      }, 1500);
    });
  });
  row.append(link, copy);
  return row;
}

function note(state: Share): HTMLElement {
  if (state.fixed) return element("p", "share-note", t("mobile.fixed"));
  if (!state.control) return element("p", "share-note", t("mobile.elsewhere"));
  return element("p", "share-note", t("mobile.warning"));
}

function draw(box: HTMLElement, state: Share): void {
  const body = element("div", "share-body");
  body.append(
    element("h2", "share-title", t("mobile.title")),
    element("p", "share-lead", t(state.url === null ? "mobile.off" : "mobile.scan")),
  );
  if (state.url !== null) body.append(address(state.url));

  if (!state.fixed) {
    const row = element("div", "share-switch");
    const toggle = element("button", "switch");
    toggle.type = "button";
    toggle.setAttribute("role", "switch");
    toggle.setAttribute("aria-checked", String(state.shared));
    toggle.setAttribute("aria-label", t("mobile.share"));
    toggle.disabled = !state.control;
    toggle.addEventListener("click", () => {
      toggle.disabled = true;
      setShare(!state.shared).then(
        (next) => {
          draw(box, next);
        },
        (refusal: unknown) => {
          draw(box, state);
          faultToast(refusal);
        },
      );
    });
    const name = element("span", "", t("mobile.share"));
    name.setAttribute("aria-hidden", "true");
    row.append(name, toggle);
    body.append(row);
  }
  body.append(note(state));

  const card = element("div", "share-card");
  card.append(tile(state), body);
  box.replaceChildren(card);
}

export function mobile(view: HTMLElement): void {
  // The view also holds the note for a small screen: draw beside it.
  const page = element("div", "mobile-page");
  const box = element("div", "mobile-box");
  page.append(title({ text: t("nav.mobile"), page: "mobile" }), box);
  view.append(page);
  share().then(
    (state) => {
      draw(box, state);
    },
    (failure: unknown) => {
      box.replaceChildren(alert({ tone: "error", title: explain(failure), failure }));
    },
  );
}
