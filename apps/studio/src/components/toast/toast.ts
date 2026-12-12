import "./toast.css";
import { type Alert, alert } from "../alert/alert.ts";
import { CLOSE, icon } from "../icon/icon.ts";
import { detail, explain, t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";
import type { Outcome } from "../../core/control.ts";
import { lightFault } from "../fault/fault.ts";
import { Failure } from "../../core/http.ts";

export type Toast = Alert;

const STAY_MS = { success: 4000, info: 5000, warning: 7000, error: null } as const;

const MAX = 3;

/** A popover, so that the top layer puts it above a modal dialog. It goes in
 *  the topmost modal dialog, which makes the rest of the page inert. */
const region = element("div", "toasts");
region.popover = "manual";
region.setAttribute("aria-live", "polite");

function host(): HTMLElement {
  const open = [...document.querySelectorAll<HTMLDialogElement>("dialog[open]")].filter((dialog) => dialog.matches(":modal"));
  return open.at(-1) ?? document.body;
}

function lift(): void {
  if (region.childElementCount === 0) return;
  // The player bar sits above the tab bar of a phone, and at the foot of the view elsewhere.
  const box = (document.querySelector(".player:not([hidden])") ?? document.querySelector(".rail"))?.getBoundingClientRect();
  const below = box !== undefined && box.top > innerHeight / 2 ? innerHeight - box.top : 0;
  region.style.setProperty("--below", `${below}px`);
}
window.addEventListener("resize", lift);

function raise(): void {
  lift();
  const parent = host();
  if (region.parentElement !== parent) {
    parent.append(region);
    // A sheet removes itself when it closes: its toasts go back to the page.
    if (parent instanceof HTMLDialogElement)
      parent.addEventListener(
        "close",
        () => {
          if (region.childElementCount > 0) raise();
        },
        { once: true },
      );
  }
  if (region.matches(":popover-open")) region.hidePopover();
  region.showPopover();
}

function remove(node: HTMLElement): void {
  node.classList.add("leaving");
  setTimeout(() => {
    node.remove();
    if (region.childElementCount === 0 && region.matches(":popover-open")) region.hidePopover();
  }, 200);
}

function timer(node: HTMLElement, ms: number): void {
  let left = ms;
  let started = Date.now();
  let id = setTimeout(() => {
    remove(node);
  }, left);
  // A pointer or the focus on the toast holds it, so the user can read it.
  const hold = (): void => {
    clearTimeout(id);
    left -= Date.now() - started;
  };
  const go = (): void => {
    started = Date.now();
    id = setTimeout(() => {
      remove(node);
    }, Math.max(left, 1500));
  };
  node.addEventListener("pointerenter", hold);
  node.addEventListener("pointerleave", go);
  node.addEventListener("focusin", hold);
  node.addEventListener("focusout", go);
}

/** A toast with the same text replaces the one on the screen. Answer the function that closes it. */
export function toast(box: Toast): () => void {
  const key = [box.tone, box.title, box.body ?? "", box.failure === undefined ? "" : detail(box.failure)].join("\n");
  for (const old of region.querySelectorAll<HTMLElement>(".toast")) if (old.dataset.key === key) old.remove();
  const node = alert(box);
  node.classList.add("toast");
  node.dataset.key = key;
  const shut = element("button", "toast-close");
  shut.type = "button";
  shut.setAttribute("aria-label", t("modal.close"));
  shut.append(icon(CLOSE));
  const close = (): void => {
    if (node.isConnected) remove(node);
  };
  shut.addEventListener("click", close);
  node.append(shut);
  region.append(node);
  while (region.querySelectorAll(".toast:not(.leaving)").length > MAX) region.querySelector<HTMLElement>(".toast:not(.leaving)")?.remove();
  const stay = STAY_MS[box.tone];
  if (stay !== null) timer(node, stay);
  raise();
  return close;
}

let busy: (() => () => void) | null = null;

/** The toast for a change that the server refused while DreamView holds the lights. The shell sets it. */
export function onBusy(show: () => () => void): void {
  busy = show;
}

/** An error toast. `title` names what failed, and the plain sentence for `failure` follows. */
export function faultToast(failure: unknown, title?: string): () => void {
  if (busy !== null && failure instanceof Failure && failure.kind === "dreamview") return busy();
  const sentence = explain(failure);
  return toast(title === undefined ? { tone: "error", title: sentence, failure } : { tone: "error", title, body: sentence, failure });
}

/** An error toast for each light of `outcomes` that did not take the change, with `name` of the light as the title. */
export function failedToasts(outcomes: Outcome[], name: (id: string) => string): void {
  for (const outcome of outcomes) if (!outcome.ok) faultToast(lightFault(outcome.error), name(outcome.id));
}
