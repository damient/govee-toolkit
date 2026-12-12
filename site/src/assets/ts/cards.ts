import { say } from "./strings.ts";
import { toast } from "./toast.ts";

interface Card {
  node: HTMLElement;
  /** One entry per model, from the `|`-separated `data-search`. */
  models: string[];
}

// The count names the models that match, not the cards.
function show(cards: Card[], needle: string): number {
  let shown = 0;
  // Each word matches on its own, so the words of a name can come in any order.
  const words = needle.split(/\s+/u).filter(Boolean);
  for (const { node, models } of cards) {
    const hits = models.filter((m) => words.every((w) => m.includes(w))).length;
    if (node.hidden === hits > 0) node.hidden = hits === 0;
    shown += hits;
  }
  return shown;
}

// The category select ships `hidden`: without this script it navigates nowhere.
export function cardsFilter(input: HTMLInputElement): void {
  const cards = [...document.querySelectorAll<HTMLElement>("[data-cards] > li")].map(
    (node): Card => ({ node, models: (node.dataset.search ?? "").split("|") }),
  );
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

  // The query lives in the URL, so the back button returns to the same list.
  const remember = () => {
    const url = new URL(location.href);
    const needle = input.value.trim();
    if (needle) url.searchParams.set("q", needle);
    else url.searchParams.delete("q");
    if (url.href !== location.href) history.replaceState(history.state, "", url);
  };

  const query = new URLSearchParams(location.search).get("q");
  if (query !== null) input.value = query;
  input.addEventListener("input", () => {
    apply();
    remember();
  });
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

// A click opens the page of the model, and a long press copies the SKU.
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
