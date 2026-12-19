// The trace of a strip from one photo of the lit light, taken from a camera block. The user pins corners of the room
// on the photo, the server fits the pose and puts each LED where its ray meets the room.

import "./trace.css";
import type { Vec3 } from "../../../../core/stage.ts";
import { type Anchor, type Detected, type Solved, detect, lightOff, lightUp, solve } from "./api.ts";
import { type Photo, drop, readPhoto, uploader } from "./photo.ts";
import { type Pane, pane } from "./overlay.ts";
import { TUNE, type Tune, controls, marksControl } from "./controls.ts";
import { type CameraPick, cameraPicker } from "./camera.ts";
import { corners, edges, room } from "./scene.ts";
import { Steps } from "./steps.ts";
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
  if (solved.path.length === 0) return t("stage.trace.fit.none");
  return t(solved.error < GOOD ? "stage.trace.fit.good" : solved.error < ROUGH ? "stage.trace.fit.rough" : "stage.trace.fit.poor");
}

class Trace {
  readonly content = element("div", "trace");
  solved: Solved | null = null;
  private readonly tune: Tune = { ...TUNE };
  private photo: Photo | null = null;
  private view: Pane | null = null;
  private zones: number | null = null;
  private leds: number | null = null;
  private found: Detected | null = null;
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
  /** The settings beside the photo, once it is in. Before, they fold under `more`. */
  private readonly side = element("aside", "trace-side");
  private more: HTMLElement | null = null;
  private sliders: HTMLElement[] = [];

  constructor(id: string, camera: CameraPick) {
    this.id = id;
    this.steps = new Steps(id, () => {
      this.refresh();
    });
    this.camera = camera;
    this.tuning = controls(this.tune, () => void this.runDetect(), () => void this.runSolve());
    for (const b of [this.retry, this.reset, this.change]) b.type = "button";
    this.retry.hidden = true;
    this.retry.addEventListener("click", () => void this.glow());
    this.reset.addEventListener("click", () => {
      this.pins.clear();
      void this.runSolve();
    });
    const head = element("div", "trace-head");
    head.append(this.status, help(t("stage.trace.lit.help")), this.retry);
    const upload = uploader((f) => void this.read(f));
    this.drop = upload.node;
    this.change.addEventListener("click", upload.pick);
    this.fitRow.append(this.fit, help(t("stage.trace.points.help")), this.reset, this.steps.next);
    this.steps.row.append(this.change);
    this.fitRow.hidden = true;
    const more = element("details", "trace-more");
    const marks = marksControl(this.tune, () => void this.glow());
    more.append(element("summary", "", t("stage.trace.adjust")), marks, this.tuning.node);
    this.more = more;
    this.side.append(element("h3", "trace-side-title", t("stage.trace.adjust")));
    this.sliders = [marks, this.tuning.node];
    const body = element("div", "trace-body");
    body.append(this.holder, this.side);
    this.steps.switch.hidden = true;
    this.steps.row.hidden = true;
    this.content.append(head, ...(camera.node ? [camera.node] : []), this.drop, body, this.fitRow, this.steps.row, more);
  }

  private refresh(): void {
    const { solved, view } = this;
    const { steps, photo } = this;
    if (view && solved) view.show({ seen: solved.camera, corners: this.corners, edges: this.edges, pins: this.pins, leds: solved.leds, step: steps.step, taps: steps.taps });
    this.drop.hidden = photo !== null;
    this.side.hidden = photo === null;
    if (photo !== null && this.more !== null && this.more.hidden === false) {
      this.side.append(...this.sliders);
      this.more.hidden = true;
    }
    steps.switch.hidden = photo === null;
    steps.show(solved?.camera ?? null, this.size(), this.fitRow);
    if (photo === null) Object.assign(this.fitRow, { hidden: true });
    steps.next.hidden = this.pins.size < PINS;
    this.fit.textContent = solved ? fitText(solved, this.pins.size) : t("stage.trace.finding");
    // The modal checks its Save button on a change in its content.
    this.content.dispatchEvent(new Event("change"));
  }

  /** The step tabs, which sit beside the title of the window. */
  get tabs(): HTMLElement {
    return this.steps.switch;
  }

  private size(): [number, number] {
    return this.found?.size ?? [this.photo?.width ?? 1, this.photo?.height ?? 1];
  }

  /** The shape to keep: the clicks along the light when there are two, else the shape that the server found. */
  shape(): Vec3[] {
    const { solved, steps } = this;
    if (!solved) return [];
    const drawn = steps.taps.length > 1 ? steps.path(solved.camera, this.size()) : [];
    return drawn.length > 1 ? drawn : solved.path;
  }

  async glow(): Promise<void> {
    this.retry.hidden = true;
    this.status.textContent = t("stage.trace.lighting");
    try {
      ({ zones: this.zones, leds: this.leds } = await lightUp(this.id, this.tune.every));
      if (!this.open) return;
      this.status.textContent = t("stage.trace.lit");
    } catch (error) {
      if (!this.open) return;
      this.status.textContent = t("stage.trace.dark");
      this.retry.hidden = false;
      faultToast(error);
    }
  }

  private async runDetect(): Promise<void> {
    const { photo, zones } = this;
    if (!photo || zones === null) return;
    const mine = (this.ticket += 1);
    try {
      const answer = await detect(photo.jpeg, { value_min: this.tune.brightness, saturation_min: this.tune.color, zones });
      if (mine !== this.ticket || !this.open) return;
      this.found = answer;
      await this.runSolve();
    } catch (error) {
      if (mine === this.ticket && this.open) faultToast(error);
    }
  }

  /** Solves again, after a change of the camera block. */
  again(): void {
    void this.runSolve();
  }

  private async runSolve(): Promise<void> {
    const { found, tune } = this;
    if (!found) return;
    const mine = (this.ticket += 1);
    const anchors = [...this.pins].flatMap(([i, px]): Anchor[] => {
      const c = this.corners[i];
      return c ? [{ room: c, px }] : [];
    });
    try {
      const answer = await solve({
        spots: found.spots,
        size: found.size,
        focal_35mm: tune.focal,
        camera: this.camera.pose(),
        anchors,
        room: room(),
        ...(this.leds === null ? {} : { leds: this.leds }),
      });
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
        insert: (i, px) => {
          this.steps.insert(i, px);
        },
      });
      this.holder.replaceChildren(this.view.node);
      this.found = null;
      this.solved = null;
      this.pins.clear();
      this.steps.taps.length = 0;
      this.steps.go("room");
      void this.runDetect();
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
    ready: () => made.shape().length > 1,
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
  if (kept) keep(id, made.shape());
}
