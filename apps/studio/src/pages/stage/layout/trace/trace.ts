// The trace of a strip from one photo of the lit light, taken from a camera block. The user pins corners of the room
// on the photo and the server fits the pose. Then the user clicks the plug, each white mark and the far end.

import "./trace.css";
import { type Anchor, type Solved, lightOff, lightUp, solve } from "./api.ts";
import { type Photo, drop, readPhoto, uploader } from "./photo.ts";
import { type Pane, pane } from "./overlay.ts";
import { TUNE, type Tune, controls, marksControl } from "./controls.ts";
import { type CameraPick, cameraPicker } from "./camera.ts";
import { corners, edges } from "./scene.ts";
import { Steps, type Traced } from "./steps.ts";
import { keep } from "./keep.ts";
import { ask } from "../../../../components/modal/modal.ts";
import { help } from "../../../../components/help/help.ts";
import { faultToast } from "../../../../components/toast/toast.ts";
import { element } from "../../../../core/dom.ts";
import { t } from "../../../../core/i18n.ts";

/** Below this mean distance on the photo, in pixels, the pinned corners fit well, and above `ROUGH` they fit badly. */
const GOOD = 6;
const ROUGH = 20;
/** The fewest pins that fit the pose. */
const PINS = 4;

function fitText(solved: Solved, pins: number): string {
  if (pins < PINS) return t("stage.trace.fit.pin", { n: String(PINS - pins) });
  return t(solved.error < GOOD ? "stage.trace.fit.good" : solved.error < ROUGH ? "stage.trace.fit.rough" : "stage.trace.fit.poor");
}

class Trace {
  readonly content = element("div", "trace");
  solved: Solved | null = null;
  private readonly tune: Tune = { ...TUNE };
  private photo: Photo | null = null;
  private view: Pane | null = null;
  private readonly pins = new Map<number, [number, number]>();
  private readonly corners = corners();
  private readonly edges = edges();
  /** Each request takes a number: an answer to an older one is dropped. */
  private ticket = 0;
  private open = true;
  private readonly status = element("p", "trace-status", t("stage.trace.lighting"));
  private readonly retry = element("button", "button", t("stage.trace.retry"));
  private readonly holder = element("div", "trace-photos");
  private readonly fit = element("p", "trace-fit");
  private readonly fitRow = element("div", "trace-head");
  private readonly reset = element("button", "button", t("stage.trace.reset"));
  private readonly change = element("button", "button", t("stage.trace.change"));
  private readonly drop: HTMLElement;
  private readonly camera: CameraPick;
  private readonly tuning: ReturnType<typeof controls>;
  private readonly id: string;
  private readonly steps: Steps;
  /** The settings beside the photo, once it is in. */
  private readonly side = element("aside", "trace-side");
  /** The state of the light: shown before the photo, and after it only when the light did not turn on. */
  private readonly head = element("div", "trace-head");

  constructor(id: string, camera: CameraPick) {
    this.id = id;
    this.steps = new Steps(() => {
      this.refresh();
    });
    this.camera = camera;
    this.tuning = controls(this.tune, () => void this.runSolve());
    for (const b of [this.retry, this.reset, this.change]) b.type = "button";
    this.retry.hidden = true;
    this.retry.addEventListener("click", () => void this.glow());
    this.reset.addEventListener("click", () => {
      this.pins.clear();
      void this.runSolve();
    });
    this.head.append(this.status, help(t("stage.trace.lit.help")), this.retry);
    const upload = uploader((f) => void this.read(f));
    this.drop = upload.node;
    this.change.addEventListener("click", upload.pick);
    this.fitRow.append(this.fit, help(t("stage.trace.points.help")), this.reset, this.steps.next);
    this.steps.row.append(this.change);
    this.fitRow.hidden = true;
    const marks = marksControl(this.tune, () => void this.glow());
    this.side.append(element("h3", "trace-side-title", t("stage.trace.adjust")), marks, this.tuning.node);
    const body = element("div", "trace-body");
    body.append(this.holder, this.side);
    this.steps.switch.hidden = true;
    this.steps.row.hidden = true;
    // The line of the step sits above the photo.
    this.content.append(this.head, ...(camera.node ? [camera.node] : []), this.drop, this.fitRow, this.steps.row, body);
  }

  private refresh(): void {
    const { solved, view } = this;
    const { steps, photo } = this;
    if (view && solved) view.show({ seen: solved.camera, corners: this.corners, edges: this.edges, pins: this.pins, step: steps.step, taps: steps.taps, refs: steps.refs });
    this.drop.hidden = photo !== null;
    this.side.hidden = photo === null;
    this.head.hidden = photo !== null && this.retry.hidden;
    steps.switch.hidden = photo === null;
    steps.show(this.fitRow);
    if (photo === null) Object.assign(this.fitRow, { hidden: true });
    steps.next.hidden = this.pins.size < PINS;
    this.fit.textContent = solved ? fitText(solved, this.pins.size) : t("stage.trace.fit.pin", { n: String(PINS) });
    // The modal checks its Save button on a change in its content.
    this.content.dispatchEvent(new Event("change"));
  }

  /** The step tabs, which sit beside the title of the window. */
  get tabs(): HTMLElement {
    return this.steps.switch;
  }

  private size(): [number, number] {
    return [this.photo?.width ?? 1, this.photo?.height ?? 1];
  }

  /** The shape to keep, once every mark is on the photo. */
  shape(): Traced | null {
    const { solved, steps } = this;
    if (!solved || !steps.done()) return null;
    const traced = steps.traced(solved.camera, this.size());
    return traced.path.length > 1 ? traced : null;
  }

  async glow(): Promise<void> {
    this.retry.hidden = true;
    this.status.textContent = t("stage.trace.lighting");
    try {
      const { zones } = await lightUp(this.id, this.tune.every);
      if (!this.open) return;
      this.steps.lit(zones, this.tune.every);
      this.status.textContent = t("stage.trace.lit");
      this.refresh();
    } catch (error) {
      if (!this.open) return;
      this.status.textContent = t("stage.trace.dark");
      this.retry.hidden = false;
      this.refresh();
      faultToast(error);
    }
  }

  /** Solves again, after a change of the camera block. */
  again(): void {
    void this.runSolve();
  }

  private async runSolve(): Promise<void> {
    const { photo, tune } = this;
    if (!photo) return;
    const mine = (this.ticket += 1);
    const anchors = [...this.pins].flatMap(([i, px]): Anchor[] => {
      const c = this.corners[i];
      return c ? [{ room: c, px }] : [];
    });
    try {
      const answer = await solve({ size: this.size(), focal_35mm: tune.focal, camera: this.camera.pose(), anchors });
      if (mine !== this.ticket || !this.open) return;
      this.solved = answer;
      // From 6 corners the fit finds the lens: the slider shows it, and the next fit starts from it.
      if (anchors.length >= 6) {
        tune.focal = answer.focal;
        this.tuning.setFocal(Math.round(answer.focal));
      }
      this.refresh();
    } catch (error) {
      if (mine === this.ticket && this.open) faultToast(error);
    }
  }

  private async read(file: File): Promise<void> {
    try {
      const photo = await readPhoto(file);
      if (!this.open) {
        drop(photo);
        return;
      }
      drop(this.photo);
      this.photo = photo;
      if (photo.focal !== null) {
        this.tune.focal = Math.max(10, Math.min(120, photo.focal));
        this.tuning.setFocal(this.tune.focal);
      }
      this.view = pane(photo, t("stage.trace.title"), {
        pin: (corner, px) => {
          this.pins.set(corner, px);
          void this.runSolve();
        },
        unpin: (corner) => {
          this.pins.delete(corner);
          void this.runSolve();
        },
        tap: (px) => {
          this.steps.tap(px);
        },
        move: (i, px) => {
          this.steps.move(i, px);
        },
        moveRef: (i, px) => {
          this.steps.moveRef(i, px);
        },
        insert: (i, px) => {
          this.steps.insert(i, px);
        },
      });
      this.holder.replaceChildren(this.view.node);
      this.solved = null;
      this.pins.clear();
      this.steps.clear();
      this.steps.go("room");
      void this.runSolve();
    } catch (error) {
      faultToast(error);
    }
  }

  /** Puts the light back and frees the photo, whatever the answer. */
  close(): void {
    this.open = false;
    void lightOff();
    drop(this.photo);
  }
}

/** A reload or a closed tab ends the page with the window open: the light goes back all the same. */
const leave = (): void => void lightOff(true);

/** Opens the trace of light `id`. The light shows its rainbow while the window is open. */
export async function openTrace(id: string): Promise<void> {
  let trace: Trace | null = null;
  const camera = cameraPicker(() => {
    trace?.again();
  });
  if (!camera) {
    await ask({ title: t("stage.trace.title"), content: element("p", "", t("stage.trace.nocamera")), actions: [{ label: t("modal.close"), value: false, primary: true }] });
    return;
  }
  const made = new Trace(id, camera);
  trace = made;
  const answer = ask({
    title: t("stage.trace.title"),
    content: made.content,
    ready: () => made.shape() !== null,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("stage.trace.save"), value: true, primary: true },
    ],
  });
  const dialog = made.content.closest("dialog");
  dialog?.classList.add("trace-modal");
  const title = dialog?.querySelector("h2");
  if (title) {
    const top = element("div", "trace-top");
    title.replaceWith(top);
    top.append(title, made.tabs);
  }
  addEventListener("pagehide", leave);
  void made.glow();
  const kept = await answer;
  removeEventListener("pagehide", leave);
  made.close();
  const traced = kept ? made.shape() : null;
  if (traced) keep(id, traced.path, traced.along);
}
