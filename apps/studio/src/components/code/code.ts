import "./code.css";
import { element } from "../../core/dom.ts";

const DIGITS = 6;

export interface CodeField {
  /** Fires `input` on each change of a box. */
  node: HTMLElement;
  value: () => string;
  /** True when every box holds a digit. */
  complete: () => boolean;
  /** Focuses the first empty box, or the last box. */
  focus: () => void;
  /** Empties every box and focuses the first one. */
  clear: () => void;
}

function boxOf(label: string, index: number, autocomplete: "one-time-code" | "off"): HTMLInputElement {
  const box = element("input", "code-digit");
  box.inputMode = "numeric";
  box.autocomplete = index === 0 ? autocomplete : "off";
  box.spellcheck = false;
  box.setAttribute("aria-label", `${label} ${index + 1}/${DIGITS}`);
  return box;
}

function go(boxes: HTMLInputElement[], index: number): void {
  const box = boxes[Math.max(0, Math.min(index, DIGITS - 1))];
  box?.focus();
  box?.select();
}

/** Writes `digits` from the box `from`, and focuses the box after the last digit. */
function fill(boxes: HTMLInputElement[], from: number, digits: string): void {
  let at = from;
  for (const digit of digits) {
    const box = boxes[at];
    if (box === undefined) break;
    box.value = digit;
    at += 1;
  }
  go(boxes, at);
}

const digitsOf = (text: string): string => text.replaceAll(/\D/gu, "");

function changed(node: HTMLElement): void {
  node.dispatchEvent(new Event("input", { bubbles: true }));
}

function keys(boxes: HTMLInputElement[], index: number, node: HTMLElement, event: KeyboardEvent): void {
  const box = boxes[index];
  if (event.key === "Backspace" && box?.value === "" && index > 0) {
    event.preventDefault();
    const before = boxes[index - 1];
    if (before) before.value = "";
    go(boxes, index - 1);
    changed(node);
  } else if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
    event.preventDefault();
    go(boxes, index + (event.key === "ArrowLeft" ? -1 : 1));
  }
}

function wire(boxes: HTMLInputElement[], index: number, node: HTMLElement): void {
  const box = boxes[index];
  if (box === undefined) return;
  box.addEventListener("focus", () => {
    box.select();
  });
  box.addEventListener("input", () => {
    const digits = digitsOf(box.value);
    box.value = "";
    if (digits !== "") fill(boxes, index, digits);
  });
  box.addEventListener("paste", (event) => {
    event.preventDefault();
    const digits = digitsOf(event.clipboardData?.getData("text") ?? "");
    if (digits === "") return;
    fill(boxes, index, digits);
    changed(node);
  });
  box.addEventListener("keydown", (event) => {
    keys(boxes, index, node, event);
  });
}

/**
 * 6 boxes of one digit. A digit moves the focus to the next box. Backspace in an empty box empties the box
 * before it and moves there. A paste or an autofill of several digits fills the boxes from the one that takes it.
 */
export function codeField(label: string, autocomplete: "one-time-code" | "off"): CodeField {
  const node = element("div", "code-field");
  node.setAttribute("role", "group");
  node.setAttribute("aria-label", label);
  const boxes = Array.from({ length: DIGITS }, (_, index) => boxOf(label, index, autocomplete));
  for (const index of boxes.keys()) wire(boxes, index, node);
  node.append(...boxes);
  const value = (): string => boxes.map((box) => box.value).join("");
  return {
    node,
    value,
    complete: () => new RegExp(`^\\d{${DIGITS}}$`, "u").test(value()),
    focus: () => {
      const empty = boxes.findIndex((box) => box.value === "");
      go(boxes, empty === -1 ? DIGITS - 1 : empty);
    },
    clear: () => {
      for (const box of boxes) box.value = "";
      go(boxes, 0);
    },
  };
}
