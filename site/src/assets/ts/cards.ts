import { say } from "./strings.ts";
import { toast } from "./toast.ts";

// One `|`-separated entry per model, so the count names the models that match.
function show(cards: HTMLElement[], needle: string): number {
  let shown = 0;
  for (const card of cards) {
    const hits = (card.dataset.search ?? "").split("|").filter((m) => !needle || m.includes(needle)).length;
    if (card.hidden === hits > 0) card.hidden = hits === 0;
    shown += hits;
  }
  return shown;
}

// The category select ships `hidden`: without this script it navigates nowhere.
// Each category is a page of its own.
export function cardsFilter(input: HTMLInputElement): void {
  const cards = [...document.querySelectorAll<HTMLElement>("[data-cards] > li")];
  const count = document.querySelector<HTMLElement>("[data-cards-count]");
  const category = document.querySelector<HTMLSelectElement>("[data-cards-category]");
  const total = Number(count?.dataset.total ?? 0);

  const apply = () => {
    const needle = input.value.trim().toLowerCase();
    const shown = show(cards, needle);
    if (count) {
      count.textContent = needle
        ? say("match", { shown, total })
        : say("total", { total, scope: count.dataset.scope ?? "" });
    }
  };

  const query = new URLSearchParams(location.search).get("q");
  if (query !== null) input.value = query;
  input.addEventListener("input", apply);
  if (category) {
    category.hidden = false;
    category.addEventListener("change", () => {
      const needle = input.value.trim();
      location.assign(needle ? `${category.value}?q=${encodeURIComponent(needle)}` : category.value);
    });
    // The back-forward cache restores the option that the reader chose.
    addEventListener("pageshow", () => {
      const own = [...category.options].find((o) => o.defaultSelected);
      if (own) category.value = own.value;
    });
  }
  apply();
}

const HOLD_MS = 500;

// A SKU badge opens the page of its model on a click and copies the SKU on a
// long press.
export function skuCopy(list: HTMLElement): void {
  let timer: number | undefined;
  let held = false;
  const cancel = () => {
    clearTimeout(timer);
    timer = undefined;
  };
  list.addEventListener("pointerdown", (event) => {
    const sku = event.target instanceof Element ? event.target.closest<HTMLElement>("a[data-sku]") : null;
    held = false;
    if (sku === null || event.button !== 0) return;
    timer = setTimeout(() => {
      held = true;
      void copySku(sku.dataset.sku ?? "");
    }, HOLD_MS);
  });
  for (const type of ["pointerup", "pointercancel", "pointerleave", "dragstart"]) list.addEventListener(type, cancel);
  list.addEventListener("click", (event) => {
    if (!(event.target instanceof Element)) return;
    if (!held || event.target.closest("[data-sku]") === null) return;
    event.preventDefault();
    held = false;
  });
  // The touch menu of a link would open on the same long press.
  list.addEventListener("contextmenu", (event) => {
    if (held || timer !== undefined) event.preventDefault();
  });
}

async function copySku(sku: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(sku);
    toast(say("sku_copied", { sku }));
  } catch {
    toast(say("copy_failed"));
  }
}
