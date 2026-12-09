// Settings > Remote access: the link to the relay, and the actions that a web page outside the LAN can run.

import "./remote.css";
import { explain, t } from "../../core/i18n.ts";
import { pathOf } from "../../core/router.ts";
import { type LinkChange, type Remote, remote, saveLink } from "../../core/remote.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { listen } from "../../core/events.ts";
import { title } from "../../components/title/title.ts";
import { alert } from "../../components/alert/alert.ts";
import { loading } from "../../components/loading/loading.ts";
import { element } from "../../core/dom.ts";
import { notice } from "../../components/notice/notice.ts";
import { help } from "../../components/help/help.ts";
import { WIFI } from "../../components/icon/icon.ts";
import { button } from "../../components/button/button.ts";
import { Failure } from "../../core/http.ts";
import { linkCard, statusLine } from "./link.ts";
import { actionList, pauseLimit, singleLimit } from "./actions.ts";
import { addButton } from "./add.ts";
import { type Targets, targets } from "./targets.ts";

const CONTACT = "contact@gvetk.com";

/** What remote access is for, and how to ask for it. `open` shows the fields of the studio ID and the key. */
function intro(open: () => void): HTMLElement {
  const mail = element("a", "button primary", t("remote.intro.ask"));
  mail.href = `mailto:${CONTACT}?subject=${encodeURIComponent(t("remote.intro.subject"))}`;
  const connect = button(t("remote.connect"));
  connect.addEventListener("click", open);
  const card = notice({ icon: WIFI, title: t("remote.intro.title"), body: t("remote.intro.body", { mail: CONTACT }), tone: "ember", actions: [mail, connect] });
  card.classList.add("remote-intro");
  return card;
}

function actionsTitle(add: HTMLElement): HTMLElement {
  const row = element("div", "remote-title");
  const head = element("h2", "section-title", t("remote.actions"));
  row.append(head, help(t("remote.warning")), add);
  return row;
}

/** The limits of all the actions, on top of the limits of each one. */
function globalLimits(state: Remote, shown: (next: Remote) => void): HTMLElement {
  const box = element("div", "remote-panel remote-global");
  const save = (change: LinkChange): void => {
    saveLink(change).then(shown, (failure: unknown) => {
      faultToast(failure);
      shown(state);
    });
  };
  const limits = element("div", "remote-limits");
  limits.append(
    singleLimit(state.single, "remote.single.all.help", (single) => {
      save({ single });
    }),
    pauseLimit(state.pause, "remote.pause.all.help", (pause) => {
      save({ pause });
    }),
  );
  box.append(element("span", "remote-global-label", t("remote.all")), limits);
  return box;
}

function loadFault(failure: unknown): HTMLElement {
  // The server answers 403 to a client on another computer.
  const local = failure instanceof Failure && failure.kind === "refused" && failure.message.includes("only this computer");
  return alert({ tone: "error", title: local ? t("remote.local") : explain(failure), failure: local ? undefined : failure });
}

export function remotePage(view: HTMLElement, signal: AbortSignal): void {
  view.append(title({ text: t("remote.title"), back: pathOf("settings") }));
  const body = element("div", "remote");
  body.append(loading());
  view.append(body);
  let known: Targets = { basic: [], stage: [], tracks: [] };
  let status: HTMLElement = element("div", "");
  // The page keeps no trace of it: each visit starts on the intro.
  let opened = false;
  const show = (state: Remote): void => {
    if (!state.verified && !opened) {
      body.replaceChildren(
        intro(() => {
          opened = true;
          show(state);
        }),
      );
      return;
    }
    status = statusLine(state.status);
    // Before the relay accepts the access, the page asks for it: an "off" line says nothing then.
    if (!state.verified) status.hidden = state.status.state === "off";
    const parts: HTMLElement[] = [status, linkCard(state, show)];
    if (state.verified) parts.push(actionsTitle(addButton(known, show)), globalLimits(state, show));
    if (state.verified && state.actions.length > 0) parts.push(actionList(state, known, show));
    body.replaceChildren(...parts);
  };
  const load = (): void => {
    Promise.all([remote(), targets()]).then(
      ([state, found]) => {
        known = found;
        if (!signal.aborted) show(state);
      },
      (failure: unknown) => {
        body.replaceChildren(loadFault(failure));
      },
    );
  };
  const stop = listen((event) => {
    if (event.kind === "remote") {
      const next = statusLine(event.status);
      next.hidden = status.hidden === true && event.status.state === "off";
      status.replaceWith(next);
      status = next;
    } else if (event.kind === "changed" && ["remote", "basic-scenes", "library", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}
