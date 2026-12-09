// Settings > Remote access: the link to the relay, and the actions that a web page outside the LAN can run.

import "./remote.css";
import { explain, t } from "../../core/i18n.ts";
import { pathOf } from "../../core/router.ts";
import { type Remote, remote } from "../../core/remote.ts";
import { listen } from "../../core/events.ts";
import { title } from "../../components/title/title.ts";
import { alert } from "../../components/alert/alert.ts";
import { loading } from "../../components/loading/loading.ts";
import { element } from "../../core/dom.ts";
import { Failure } from "../../core/http.ts";
import { linkCard, statusLine } from "./link.ts";
import { actionList } from "./actions.ts";
import { addForm } from "./add.ts";
import { type Targets, targets } from "./targets.ts";

const CONTACT = "contact@gvetk.com";

function request(): HTMLElement {
  const line = element("p", "remote-note");
  const mail = element("a", "", CONTACT);
  mail.href = `mailto:${CONTACT}`;
  line.append(t("remote.request"), " ", mail);
  return line;
}

export function remotePage(view: HTMLElement, signal: AbortSignal): void {
  view.append(title({ text: t("remote.title"), back: pathOf("settings") }));
  const body = element("div", "remote");
  body.append(loading());
  view.append(body);
  let known: Targets = { basic: [], stage: [], tracks: [] };
  let status: HTMLElement = element("div", "");
  const show = (state: Remote): void => {
    status = statusLine(state.status);
    const parts: HTMLElement[] = [status, linkCard(state, show)];
    if (!state.keySaved || state.studioId === null) parts.push(request());
    parts.push(alert({ tone: "warning", title: t("remote.warning") }), element("h2", "section-title", t("remote.actions")), addForm(known, show));
    if (state.actions.length > 0) parts.push(actionList(state, known, show));
    body.replaceChildren(...parts);
  };
  const load = (): void => {
    Promise.all([remote(), targets()]).then(
      ([state, found]) => {
        known = found;
        if (!signal.aborted) show(state);
      },
      (failure: unknown) => {
        // The server answers 403 to a client on another computer.
        const local = failure instanceof Failure && failure.kind === "refused" && failure.message.includes("only this computer");
        const text = local ? t("remote.local") : explain(failure);
        body.replaceChildren(alert({ tone: "error", title: text, failure: local ? undefined : failure }));
      },
    );
  };
  const stop = listen((event) => {
    if (event.kind === "remote") {
      const next = statusLine(event.status);
      status.replaceWith(next);
      status = next;
    } else if (event.kind === "changed" && ["remote", "basic-scenes", "library", "all"].includes(event.what)) load();
  });
  signal.addEventListener("abort", stop);
  load();
}
