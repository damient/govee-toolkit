import { faultToast, toast } from "../toast/toast.ts";
import { confirmLeave } from "../modal/modal.ts";
import { button } from "../button/button.ts";
import { guard } from "../../core/router.ts";
import { stable } from "../../core/same.ts";
import { t } from "../../core/i18n.ts";

/** The data of the last save. An edit that brings each value back to it is no change. */
export class Saved {
  private stored: string;
  private readonly read: () => unknown;

  constructor(read: () => unknown) {
    this.read = read;
    this.stored = this.text();
  }

  /** The text of the data now, to give to `take` once the write is done. */
  text(): string {
    return stable(this.read());
  }

  take(text: string = this.text()): void {
    this.stored = text;
  }

  dirty(): boolean {
    return this.text() !== this.stored;
  }
}

export interface SaveSpec {
  /** A leave asks first while it answers true. */
  dirty: () => boolean;
  /** Save is on while it answers true. Without it, while `dirty` answers true. */
  ready?: () => boolean;
  /** A rejection shows in a toast, and the page keeps the change. */
  write: () => Promise<void>;
  label?: string;
  /** The title of the toast after a save. Without it, no toast. */
  saved?: string;
  failed?: () => string | undefined;
  leave: string;
}

export interface SaveButton {
  button: HTMLButtonElement;
  update: () => void;
}

/** Also on Cmd or Ctrl and S. A leave with changes that are not saved asks first. */
export function saveButton(spec: SaveSpec, signal: AbortSignal): SaveButton {
  const node = button(spec.label ?? t("stage.save"), { primary: true });
  let busy = false;
  const update = (): void => {
    node.disabled = busy || !(spec.ready ?? spec.dirty)();
  };
  node.addEventListener("click", () => {
    const failed = spec.failed?.();
    busy = true;
    update();
    spec
      .write()
      .then(() => {
        if (spec.saved !== undefined) toast({ tone: "success", title: spec.saved });
      })
      .catch((error: unknown) => {
        faultToast(error, failed);
      })
      .finally(() => {
        busy = false;
        update();
      });
  });
  addEventListener("keydown", (event) => {
    if (!(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== "s") return;
    event.preventDefault();
    if (!node.disabled) node.click();
  }, { signal });
  guard(() => (spec.dirty() ? confirmLeave(spec.leave) : Promise.resolve(true)), signal);
  addEventListener("beforeunload", (event) => {
    if (spec.dirty()) event.preventDefault();
  }, { signal });
  update();
  return { button: node, update };
}
