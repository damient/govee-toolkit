// The two steps of a trace on the photo: line up the room with its corners, then click along the light from the plug.
// Each click lands in the room where its ray meets a block, a wall or the floor.

import type { Vec3 } from "../../../../core/stage.ts";
import type { Seen } from "./api.ts";
import { cast } from "./scene.ts";
import { lengthOf } from "../free.ts";
import { device } from "../model.ts";
import { seg } from "../../../../components/seg/seg.ts";
import { help } from "../../../../components/help/help.ts";
import { element } from "../../../../core/dom.ts";
import { t } from "../../../../core/i18n.ts";

type Px = [number, number];
export type Step = "room" | "light";

const metres = (v: number): string => (Math.round(v * 10) / 10).toFixed(1);

function button(text: string, run: () => void, primary = false): HTMLButtonElement {
  const b = element("button", primary ? "button primary" : "button", text);
  b.type = "button";
  b.addEventListener("click", run);
  return b;
}

export class Steps {
  step: Step = "room";
  readonly taps: Px[] = [];
  /** The step switch, shown once the photo is in. */
  readonly switch: HTMLElement;
  /** The line of the light step: what is drawn and its buttons. */
  readonly row = element("div", "trace-head");
  /** The button of the room step that goes to the light step. */
  readonly next: HTMLButtonElement;
  private readonly text = element("p", "trace-fit");
  private readonly set: (step: Step) => void;
  private readonly id: string;
  private readonly changed: () => void;

  constructor(id: string, changed: () => void) {
    this.id = id;
    this.changed = changed;
    const picker = seg({
      label: t("stage.trace.steps"),
      choices: [
        { value: "room", label: t("stage.trace.step.room") },
        { value: "light", label: t("stage.trace.step.light") },
      ],
      value: "room",
      change: (v) => {
        this.go(v);
      },
    });
    this.switch = picker.node;
    this.set = (v) => {
      picker.set(v);
    };
    this.next = button(t("stage.trace.next"), () => {
      this.go("light");
    }, true);
    const undo = button(t("stage.trace.undo"), () => {
      this.taps.pop();
      changed();
    });
    const clear = button(t("stage.trace.clear"), () => {
      this.taps.length = 0;
      changed();
    });
    this.row.append(this.text, help(t("stage.trace.taps.help")), undo, clear);
  }

  go(step: Step): void {
    this.step = step;
    this.set(step);
    this.changed();
  }

  tap(px: Px): void {
    this.taps.push(px);
    this.changed();
  }

  move(index: number, px: Px): void {
    if (index < 0 || index >= this.taps.length) return;
    this.taps[index] = px;
    this.changed();
  }

  insert(index: number, px: Px): void {
    this.taps.splice(index, 0, px);
    this.changed();
  }

  /** The clicks in the room, from the plug. A click that meets nothing drops out. */
  path(seen: Seen, size: Px): Vec3[] {
    return this.taps.flatMap((px) => {
      const p = cast(seen, size, px);
      return p ? [p] : [];
    });
  }

  /** Shows the step: the room step keeps the corner line, the light step this row. */
  show(seen: Seen | null, size: Px, fitRow: HTMLElement): void {
    const light = this.step === "light";
    this.row.hidden = !light;
    fitRow.hidden = light;
    const done = seen ? lengthOf(this.path(seen, size)) : 0;
    const length = device(this.id)?.length ?? null;
    if (this.taps.length === 0) this.text.textContent = t("stage.trace.taps.start");
    else if (length === null) this.text.textContent = t("stage.draw.done", { done: metres(done) });
    else this.text.textContent = t("stage.draw.of", { done: metres(done), length: metres(length) });
  }
}
