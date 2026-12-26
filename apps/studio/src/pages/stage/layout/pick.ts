import type { Fixture } from "../../../core/stage.ts";
import { changed, checkpoint, regroup, state } from "../../../components/room-view/model.ts";
import { element } from "../../../core/dom.ts";
import { familyIcon } from "../../../components/family/family.ts";
import { normalize } from "../../../components/room-view/lamp.ts";

function candidates(all: Fixture[]): Fixture[] {
  return [...all, ...state.devices.filter((d) => !all.some((f) => f.id === d.id))];
}

/** A change applies at once, and Undo takes it back. */
export function lightList(all: Fixture[]): HTMLElement {
  const every = candidates(all);
  const list = element("fieldset", "stage-pick");
  const inputs = every.map((fixture) => {
    const row = element("label", "stage-pick-row");
    const input = element("input", "");
    Object.assign(input, { type: "checkbox", value: fixture.id, checked: state.devices.some((d) => d.id === fixture.id) });
    const mark = element("span", "chip-icon");
    mark.append(familyIcon(fixture));
    row.append(input, mark, element("span", "chip-label", fixture.name ?? fixture.sku ?? fixture.id));
    list.append(row);
    return input;
  });
  list.addEventListener("change", () => {
    const ids = new Set(inputs.filter((input) => input.checked).map((input) => input.value));
    checkpoint();
    regroup(
      every.filter((fixture) => ids.has(fixture.id)),
      normalize,
    );
    changed();
  });
  return list;
}

export function choose(open: boolean): void {
  if (state.choosing === open) return;
  state.choosing = open;
  // The side keeps a section that holds the focus: the list must lose it to close.
  if (!open && document.activeElement instanceof HTMLElement) document.activeElement.blur();
  changed({ save: false });
}

export function closeOutside(side: HTMLElement, signal: AbortSignal): void {
  document.addEventListener(
    "pointerdown",
    (event) => {
      const card = side.querySelector(".stage-pick-card");
      if (state.choosing && event.target instanceof Node && card?.contains(event.target) !== true) choose(false);
    },
    { capture: true, signal },
  );
  document.addEventListener(
    "keydown",
    (event) => {
      if (state.choosing && event.key === "Escape") choose(false);
    },
    { signal },
  );
}
