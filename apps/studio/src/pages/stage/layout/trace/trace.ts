// The trace of a strip from one photo of the lit light, taken from a camera block. The user pins corners of the room
// on the photo and the server fits the pose. Then the user clicks the plug, each white mark and the far end.

import "./trace.css";
import { type Anchor, type Solved, lightOff, lightUp, scaleOf, solve } from "./api.ts";
import { type Photo, drop, readPhoto, uploader } from "./photo.ts";
import { type Pane, pane } from "./overlay.ts";
import { MAIN } from "../lens.ts";
import type { CameraPick } from "./camera.ts";
import { corners, edges } from "./scene.ts";
import { Steps, type Traced } from "./steps.ts";
import { linear } from "./keep.ts";
import { help } from "../../../../components/help/help.ts";
import { faultToast } from "../../../../components/toast/toast.ts";
import { alert } from "../../../../components/alert/alert.ts";
import { element } from "../../../../core/dom.ts";
import { explain, t } from "../../../../core/i18n.ts";
import { clamp } from "../../../../core/math.ts";

/** The fewest pins that fit the pose. */
const PINS = 4;
/** The light shows a white LED every this many LEDs. */
const EVERY = 20;

/** The user judges the fit: a mean distance on the photo says little about a room that does not line up. */
function fitText(pins: number): string {
  return pins < PINS ? t("stage.trace.fit.pin", { n: String(PINS - pins) }) : t("stage.trace.fit.ask");
}

export class Trace {
  readonly content = element("div", "trace");
  solved: Solved | null = null;
  /** The 35 mm equivalent focal length that the next fit starts from. */
  private focal = MAIN;
  private photo: Photo | null = null;
  private view: Pane | null = null;
  private readonly pins = new Map<number, [number, number]>();
  private readonly corners = corners();
  private readonly edges = edges();
  /** Each request takes a number: an answer to an older one is dropped. */
  private ticket = 0;
  private open = true;
  private readonly status = element("p", "trace-status", t("stage.trace.lighting"));
  private readonly lit = help(t("stage.trace.lit.help"));
  private readonly retry = element("button", "button", t("stage.trace.retry"));
  private readonly holder = element("div", "trace-photos");
  private readonly fitRow = element("div", "trace-head");
  private readonly reset = element("button", "button", t("stage.trace.reset"));
  /** The step after this one, in the footer of the window. */
  private readonly next = element("button", "button primary");
  /** The Save button of the window, shown on the last step alone. */
  private keep: HTMLElement | null = null;
  private readonly drop: HTMLElement;
  private readonly busy: (on: boolean) => void;
  /** A photo is read: the drop zone shows the wait, and Next waits for the photo. */
  private reading = false;
  private readonly camera: CameraPick;
  private readonly id: string;
  /** The gap of the white LEDs, 0 for a light that takes none. */
  private readonly every: number;
  private readonly steps: Steps;
  /** The light shows its rainbow: on the photo step alone. */
  private glowing = false;
  /** The state of the light, on the photo step. */
  private readonly head = element("div", "trace-head");

  constructor(id: string, camera: CameraPick) {
    this.id = id;
    this.every = linear(id) ? 0 : EVERY;
    this.steps = new Steps(() => {
      this.refresh();
    }, this.every > 0);
    this.camera = camera;
    for (const b of [this.retry, this.reset, this.next]) b.type = "button";
    this.next.addEventListener("click", () => {
      this.steps.go(this.steps.step === "photo" ? "room" : "light");
    });
    this.retry.hidden = true;
    this.retry.addEventListener("click", () => void this.glow());
    this.reset.addEventListener("click", () => {
      this.pins.clear();
      void this.runSolve();
    });
    this.head.append(this.status, this.lit);
    const upload = uploader((f) => void this.read(f));
    this.drop = upload.node;
    this.busy = upload.busy;
    this.fitRow.hidden = true;
    this.steps.switch.hidden = true;
    this.steps.row.hidden = true;
    // The line of the step sits above the photo.
    this.content.append(this.head, ...(camera.node ? [camera.node] : []), this.drop, this.fitRow, this.steps.row, this.holder);
  }

  private refresh(): void {
    const { solved, view } = this;
    const { steps, photo } = this;
    const first = steps.step === "photo";
    if (view && solved) view.show({ seen: solved.camera, corners: this.corners, edges: this.edges, pins: this.pins, step: steps.step === "light" ? "light" : "room", marks: steps.mode === "marks", taps: steps.taps, refs: steps.refs });
    this.drop.hidden = !first;
    this.next.hidden = steps.step === "light";
    this.next.textContent = t(first ? "stage.trace.next.room" : "stage.trace.next");
    this.next.disabled = first ? photo === null || this.reading : this.pins.size < PINS;
    if (this.keep) this.keep.hidden = steps.step !== "light";
    this.holder.hidden = first;
    this.head.hidden = !first;
    if (this.camera.node) this.camera.node.hidden = !first;
    steps.switch.hidden = photo === null;
    steps.show(this.fitRow);
    this.light(first);
    const fit = fitText(solved ? this.pins.size : 0);
    this.fitRow.replaceChildren(alert({ tone: "info", title: fit, body: t("stage.trace.points.help"), actions: [this.reset] }));
    // The modal checks its Save button on a change in its content.
    this.content.dispatchEvent(new Event("change"));
  }

  /** Puts Next before the Save button of the window. */
  footer(buttons: HTMLElement): void {
    this.keep = buttons.querySelector(".primary");
    buttons.insertBefore(this.next, this.keep);
    this.refresh();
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

  /** Lights the rainbow on the photo step, and puts the light back on the other steps. */
  private light(on: boolean): void {
    if (on === this.glowing || !this.open) return;
    if (on) void this.glow();
    else {
      this.glowing = false;
      void lightOff();
    }
  }

  async glow(): Promise<void> {
    this.glowing = true;
    this.retry.hidden = true;
    this.status.textContent = t("stage.trace.lighting");
    this.head.replaceChildren(this.status, this.lit);
    try {
      const { zones } = await lightUp(this.id, this.every);
      if (!this.open) return;
      // The user left the photo step while the light answered.
      if (!this.glowing) void lightOff();
      this.steps.lit(zones, this.every);
      this.status.textContent = t("stage.trace.lit");
      this.refresh();
    } catch (error) {
      if (!this.open) return;
      this.retry.hidden = false;
      this.head.replaceChildren(alert({ tone: "warning", title: explain(error), body: t("stage.trace.dark.body"), failure: error, actions: [this.retry] }));
      this.refresh();
      // A photo taken earlier shows the marks: the catalog gives their LEDs.
      const zones = await scaleOf(this.id).catch(() => 0);
      if (!this.open || zones === 0) return;
      this.steps.lit(zones, this.every);
      this.refresh();
    }
  }

  /** Solves again, after a change of the camera block. */
  again(): void {
    void this.runSolve();
  }

  private async runSolve(): Promise<void> {
    const { photo } = this;
    if (!photo) return;
    const mine = (this.ticket += 1);
    const anchors = [...this.pins].flatMap(([i, px]): Anchor[] => {
      const c = this.corners[i];
      return c ? [{ room: c, px }] : [];
    });
    try {
      const answer = await solve({ size: this.size(), focal_35mm: this.focal, camera: this.camera.pose(), anchors });
      if (mine !== this.ticket || !this.open) return;
      this.solved = answer;
      // From 6 corners the fit finds the lens, and the next fit starts from it.
      if (anchors.length >= 6) this.focal = answer.focal;
      this.refresh();
    } catch (error) {
      if (mine === this.ticket && this.open) faultToast(error);
    }
  }

  /** Shows the wait while the photo opens: a HEIC photo takes seconds. */
  private async read(file: File): Promise<void> {
    this.reading = true;
    this.busy(true);
    this.refresh();
    await this.load(file);
    this.reading = false;
    this.busy(false);
    this.refresh();
  }

  private async load(file: File): Promise<void> {
    try {
      const photo = await readPhoto(file);
      if (!this.open) {
        drop(photo);
        return;
      }
      drop(this.photo);
      this.photo = photo;
      if (photo.focal !== null) this.focal = clamp(photo.focal, [10, 120]);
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
