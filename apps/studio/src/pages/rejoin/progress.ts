import { type Key, t } from "../../core/i18n.ts";
import { loading } from "../../components/loading/loading.ts";
import { ALERT, ARROW, WIFI, icon } from "../../components/icon/icon.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
import { element } from "../../core/dom.ts";

/** `at` is the step that runs or that failed: 0 sends the network, 1 waits for the light on it. `text` says why it failed. */
export type Phase = { kind: "waiting" } | { kind: "running"; at: 0 | 1 } | { kind: "done" } | { kind: "failed"; at: 0 | 1; text: string };

type Mark = "todo" | "running" | "done" | "failed";

const STEPS: { d: string; todo: Key; done: Key }[] = [
  { d: ARROW, todo: "rejoin.sending", done: "rejoin.sent" },
  { d: WIFI, todo: "rejoin.connecting", done: "rejoin.connected" },
];

function markOf(phase: Phase, index: number): Mark {
  if (phase.kind === "done") return "done";
  if (phase.kind === "waiting" || index > phase.at) return "todo";
  if (index < phase.at) return "done";
  return phase.kind === "running" ? "running" : "failed";
}

/** The two steps of one light. Each one names its state in a tooltip. */
export function progress(phase: Phase): HTMLElement {
  const row = element("div", "rejoin-steps");
  for (const [index, step] of STEPS.entries()) {
    const mark = markOf(phase, index);
    const text = phase.kind === "failed" && mark === "failed" ? phase.text : t(mark === "done" ? step.done : step.todo);
    const node = element("span", `rejoin-step ${mark}`);
    node.tabIndex = 0;
    node.setAttribute("role", "img");
    node.setAttribute("aria-label", text);
    tooltip(node, text);
    if (mark === "running") node.append(loading({ size: "s" }));
    else node.append(icon(mark === "failed" ? ALERT : step.d));
    row.append(node);
  }
  return row;
}
