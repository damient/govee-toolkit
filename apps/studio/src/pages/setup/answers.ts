import { type Found } from "../../core/api.ts";
import { status } from "../../core/control.ts";
import { type Answer, byLabel, stateDot } from "./room.ts";

/** The status answer of each light of the rooms step, and the order of the pool that follows from it. */
export class Answers {
  private readonly answers = new Map<string, boolean>();
  private sorting: ReturnType<typeof setTimeout> | undefined;
  private readonly root: HTMLElement;
  private readonly lights: Found[];

  /** Ask each light of `lights` for its state. `signal` cancels the requests: a light that does not answer holds a connection. */
  constructor(root: HTMLElement, lights: Found[], signal: AbortSignal) {
    this.root = root;
    this.lights = lights;
    for (const light of lights) {
      const settle = (answer: boolean): void => {
        if (!signal.aborted) this.settle(light.id, answer);
      };
      status(light.id, false, signal).then(
        (answer) => {
          settle(answer !== null);
        },
        () => {
          settle(false);
        },
      );
    }
  }

  get(id: string): Answer {
    return this.answers.get(id);
  }

  /** The lights that answer first, then by name. */
  order(lights: Found[]): Found[] {
    const late = (light: Found): number => (this.answers.get(light.id) === true ? 0 : 1);
    const sorted = [...lights];
    sorted.sort((a, b) => late(a) - late(b) || byLabel(a, b));
    return sorted;
  }

  /** Swap the dot in place: a render in the middle of a drag would drop the gesture. */
  private settle(id: string, answer: boolean): void {
    this.answers.set(id, answer);
    for (const dot of this.root.querySelectorAll<HTMLElement>(`[data-dot="${CSS.escape(id)}"]`)) dot.replaceWith(stateDot(id, answer));
    clearTimeout(this.sorting);
    this.sorting = setTimeout(() => {
      this.resort();
    }, 300);
  }

  /** Move the chips of the pool to the order of `order`. A drag in progress puts the move off. */
  private resort(): void {
    if (this.root.classList.contains("dragging")) {
      this.sorting = setTimeout(() => {
        this.resort();
      }, 300);
      return;
    }
    const list = this.root.querySelector(".pool-lights");
    if (list === null) return;
    const place = new Map(this.order(this.lights).map((light, at) => [`pool:${light.id}`, at]));
    const chips = [...list.querySelectorAll<HTMLElement>(":scope > [data-chip]")];
    const at = (chip: HTMLElement): number => place.get(chip.dataset.chip ?? "") ?? 0;
    const focused = document.activeElement;
    chips.sort((a, b) => at(a) - at(b));
    list.append(...chips);
    if (focused instanceof HTMLElement && list.contains(focused)) focused.focus();
  }
}
