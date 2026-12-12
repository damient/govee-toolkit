// The modal that replaces the palette of the Music mode with a ready-made one.

import { LIMITS } from "../../core/dreamview.ts";
import { presets } from "../../core/palettes.ts";
import { t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";
import { ask } from "../../components/modal/modal.ts";
import { seg } from "../../components/seg/seg.ts";
import { toneButton } from "../../components/tone/tone.ts";

const FEWEST = 2;

/** Asks for a palette. Answers `null` when the user cancels. `current` gives the first count. */
export async function pickPreset(current: number): Promise<string[] | null> {
  const most = LIMITS.palette[1];
  let count = Math.min(most, Math.max(FEWEST, current));
  let picked: number | null = null;
  const content = element("div", "dreamview-presets");
  const grid = element("div", "dreamview-preset-grid");
  const draw = (): void => {
    grid.style.setProperty("--count", String(count));
    grid.replaceChildren(
      ...presets(count).map((colors, place) => {
        const button = toneButton(colors, place, t("dreamview.palette.preset", { n: String(place + 1) }));
        button.setAttribute("aria-pressed", String(place === picked));
        button.addEventListener("click", () => {
          picked = place;
          for (const other of grid.children) other.setAttribute("aria-pressed", String(other === button));
          content.dispatchEvent(new Event("change"));
        });
        return button;
      }),
    );
  };
  const counts = Array.from({ length: most - FEWEST + 1 }, (_, at) => String(FEWEST + at));
  const picker = seg({
    label: t("dreamview.palette.count"),
    choices: counts.map((value) => ({ value, label: value })),
    value: String(count),
    change: (value) => {
      count = Number(value);
      draw();
    },
  });
  picker.node.classList.add("dreamview-preset-count");
  content.append(picker.node, grid);
  draw();
  const yes = await ask({
    title: t("dreamview.palette.presets"),
    content,
    ready: () => picked !== null,
    outside: true,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("dreamview.palette.apply"), value: true, primary: true },
    ],
  });
  return yes && picked !== null ? (presets(count)[picked] ?? null) : null;
}
