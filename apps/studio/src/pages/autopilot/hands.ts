// What users took while the program runs: each change with Give back, and the room level.

import { type Running, type Status, type Takeover, giveBack, runningOf, setLevel } from "../../core/autopilot.ts";
import { type Found, devices, labelOf as lightName } from "../../core/api.ts";
import { type Key, t } from "../../core/i18n.ts";
import { type RemoteAction, remote } from "../../core/remote.ts";
import { type Targets, labelOf as runName } from "../remote/targets.ts";
import { button } from "../../components/button/button.ts";
import { clockOf } from "./labels.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { help } from "../../components/help/help.ts";
import { listen } from "../../core/events.ts";

interface Names {
  lights: Found[];
  actions: RemoteAction[];
  known: Targets;
}

/** The lights that a row names, then `+N`. */
const SHOWN = 3;

const LOOKS: Record<string, Key> = {
  color: "autopilot.hands.look.color",
  color_temp: "autopilot.hands.look.color_temp",
  scene: "autopilot.hands.look.scene",
  drawing: "autopilot.hands.look.drawing",
  segment: "autopilot.hands.look.segment",
  music: "autopilot.hands.look.music",
};

const ROUTES: Record<string, Key> = {
  play: "autopilot.hands.player.play",
  pause: "autopilot.hands.player.pause",
  stop: "autopilot.hands.player.stop",
  seek: "autopilot.hands.player.seek",
  lift: "autopilot.hands.player.stop",
  scene: "autopilot.hands.player.scene",
};

/** The parts of a change with no origin: what the user set. */
function changeName(change: Record<string, unknown>): string {
  const parts: string[] = [];
  const route = ROUTES[String(change["player"])];
  if (route !== undefined) parts.push(t(route));
  if (typeof change["power"] === "boolean") parts.push(t(change["power"] ? "autopilot.hands.on" : "autopilot.hands.off"));
  const look = LOOKS[String(change["look"])];
  if (look !== undefined) parts.push(t(look));
  if (typeof change["brightness"] === "number") parts.push(t("autopilot.hands.brightness", { level: String(change["brightness"]) }));
  return parts.join(" · ");
}

/** The scene, the action or the values of a change. */
function whatOf(takeover: Takeover, names: Names): string {
  const origin = takeover.origin ?? "";
  const at = origin.indexOf(":");
  const [kind, id] = at < 0 ? ["", ""] : [origin.slice(0, at), origin.slice(at + 1)];
  const { known } = names;
  const found = (list: { id: string; name: string }[]): string | undefined => list.find((item) => item.id === id)?.name;
  let name: string | undefined;
  if (kind === "basic") name = found(known.basic);
  else if (kind === "stage") name = found(known.stage);
  else if (kind === "track") name = found(known.tracks);
  else if (kind === "remote") {
    const action = names.actions.find((item) => item.id === id);
    if (action !== undefined) name = runName(action.run, known);
  }
  return name ?? (changeName(takeover.change) || t("autopilot.missing"));
}

function lightsOf(takeover: Takeover, names: Names): string {
  const ids = Object.keys(takeover.lights);
  if (ids.length === 0) return t("autopilot.hands.player");
  const named = ids.map((id) => {
    const light = names.lights.find((item) => item.id.toUpperCase() === id.toUpperCase());
    return light === undefined ? id : lightName(light);
  });
  const more = named.length - SHOWN;
  return more > 0 ? `${named.slice(0, SHOWN).join(", ")} +${String(more)}` : named.join(", ");
}

function row(program: string, takeover: Takeover, names: Names, shown: (next: Status) => void): HTMLElement {
  const node = element("li", "autopilot-hand");
  const source = t(takeover.client === "remote" ? "autopilot.hands.remote" : "autopilot.hands.manual");
  const text = element("div", "autopilot-hand-text");
  text.append(element("span", "autopilot-hand-what", whatOf(takeover, names)), element("span", "autopilot-meta", `${source} · ${lightsOf(takeover, names)} · ${clockOf(takeover.since)}`));
  const back = button(t("autopilot.hands.release"));
  back.addEventListener("click", () => {
    back.disabled = true;
    giveBack(program, takeover.id).then(
      (state) => {
        shown(state.status);
      },
      (failure: unknown) => {
        back.disabled = false;
        faultToast(failure);
      },
    );
  });
  node.append(text, back);
  return node;
}

/** The room level: a slider that sends its value when the user lets go. */
function levelOf(status: Running, shown: (next: Status) => void): HTMLElement {
  const node = element("label", "autopilot-level");
  const slider = element("input", "autopilot-level-slider");
  slider.type = "range";
  slider.min = "1";
  slider.max = "100";
  slider.value = String(status.level);
  const value = element("span", "autopilot-meta", `${String(status.level)} %`);
  slider.addEventListener("input", () => {
    value.textContent = `${slider.value} %`;
  });
  slider.addEventListener("change", () => {
    setLevel(status.program, Number(slider.value)).then(
      (state) => {
        shown(state.status);
      },
      (failure: unknown) => faultToast(failure),
    );
  });
  node.append(element("span", "autopilot-hand-what", t("autopilot.level")), help(t("autopilot.level.help")), slider, value);
  return node;
}

/** Hidden while `program` does not run. */
export function handsPanel(program: string | null, status: Status, known: Targets, signal: AbortSignal): HTMLElement {
  const holder = element("section", "autopilot-panel autopilot-hands");
  let names: Names = { lights: [], actions: [], known };
  let last = status;
  const show = (next: Status): void => {
    last = next;
    const run = runningOf(next, program);
    holder.hidden = run === undefined;
    if (run === undefined) {
      holder.replaceChildren();
      return;
    }
    const head = element("div", "autopilot-section-head");
    head.append(element("h3", "autopilot-name", t("autopilot.hands")), help(t("autopilot.hands.help")));
    if (run.takeovers.length > 1) {
      const all = button(t("autopilot.hands.release_all"));
      all.addEventListener("click", () => {
        all.disabled = true;
        giveBack(run.program, null).then(
          (state) => {
            show(state.status);
          },
          (failure: unknown) => {
            all.disabled = false;
            faultToast(failure);
          },
        );
      });
      head.append(all);
    }
    const list = element("ul", "autopilot-hands-list");
    // The newest first.
    for (const takeover of run.takeovers) list.prepend(row(run.program, takeover, names, show));
    const empty = element("p", "autopilot-meta", t("autopilot.hands.none"));
    holder.replaceChildren(head, run.takeovers.length > 0 ? list : empty, levelOf(run, show));
  };
  show(status);
  Promise.all([devices().catch(() => []), remote().then((state) => state.actions, () => [])]).then(([lights, actions]) => {
    names = { lights, actions, known };
    if (!signal.aborted) show(last);
  }, () => null);
  const stop = listen((event) => {
    if (event.kind === "autopilot") show(event.status);
  });
  signal.addEventListener("abort", stop);
  return holder;
}
