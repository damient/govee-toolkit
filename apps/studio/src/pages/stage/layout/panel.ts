import type { Block, Fixture, Placed, Vec3 } from "../../../core/stage.ts";
import { changed, checkpoint, device, label, round, select, selected, shape, state } from "./model.ts";
import { choose, lightList } from "./pick.ts";
import { count, links, rotateChain, straight, tilt } from "./strip.ts";
import { chainOf, row as lineUp, valid } from "./flood.ts";
import { erase, tool } from "./keys.ts";
import { spin, tip } from "./lamp.ts";
import { textField, triple } from "./fields.ts";
import { isScreen, screenSize } from "./screen.ts";
import { hasFront, kindOf } from "./furniture.ts";
import { kindFields } from "./kinds.ts";
import { isCamera } from "./camera.ts";
import { blocksSection } from "./next.ts";
import { kindName } from "./widgets.ts";
import { findButton, swapMenu } from "./swap.ts";
import { turnFacing } from "./tv.ts";
import { soundSection } from "./audio.ts";
import { frontOrientation, lampOrientation, turnFronts } from "./orient.ts";
import { BACK, CLOSE, PLUS, TRASH, icon } from "../../../components/icon/icon.ts";
import { KIND_ICONS } from "./tiles.ts";
import { element } from "../../../core/dom.ts";
import { familyIcon } from "../../../components/family/family.ts";
import { help } from "../../../components/help/help.ts";
import { toggle } from "../../../components/switch/switch.ts";
import { button as labeled, iconButton } from "../../../components/button/button.ts";
import { t } from "../../../core/i18n.ts";

const SPIN = "M3 12a9 4.5 0 1 0 9-4.5M14.8 5.2L12 7.5l2.8 2.3";
const TIP = "M12 3a4.5 9 0 1 1-4.5 9M5.2 14.8L7.5 12l2.3 2.8";
const STRAIGHT = "M4 12h16";
const XYZ = ["x", "y", "z"] as const;

function section(title: string, ...nodes: (Node | null)[]): HTMLElement {
  const box = element("section", "stage-section");
  box.append(element("h2", "stage-section-title", title), ...nodes.filter((node) => node !== null));
  return box;
}

/** A click picks a light, a click in the view puts it there. */
function toPlace(all: Fixture[]): HTMLElement {
  const placed = new Set(state.lights.map((l) => l.device));
  const loose = state.devices.filter((d) => !placed.has(d.id));
  const head = element("h2", "stage-section-title", t(state.choosing ? "stage.lights" : "stage.place.title"));
  const add = state.choosing ? iconButton(CLOSE, t("modal.close")) : iconButton(PLUS, t("stage.lights.add"));
  add.classList.add("stage-section-action");
  add.addEventListener("click", () => {
    choose(!state.choosing);
  });
  if (!state.choosing) head.append(help(t("stage.place.help")));
  head.append(add);
  const box = element("section", state.choosing ? "stage-section stage-pick-card choosing" : "stage-section stage-pick-card");
  box.append(head);
  if (state.choosing) {
    box.append(lightList(all));
    return box;
  }
  const list = element("div", "stage-chips");
  list.append(blockChip());
  for (const d of loose) {
    const chip = element("button", "chip stage-chip");
    chip.type = "button";
    chip.setAttribute("aria-pressed", String(state.placing === d.id));
    const mark = element("span", "chip-icon");
    mark.append(familyIcon(d));
    chip.append(mark, element("span", "chip-label", label(d.id)));
    chip.addEventListener("click", () => {
      if (state.placing === d.id) tool("select");
      else tool("place", d.id);
    });
    list.append(chip);
  }
  box.append(list);
  if (state.devices.length === 0) box.append(element("p", "stage-quiet", t("stage.place.empty")));
  else if (loose.length === 0) box.append(element("p", "stage-quiet", t("stage.place.done")));
  return box;
}

/** The first chip of the list opens the block tool. */
function blockChip(): HTMLButtonElement {
  const chip = element("button", "chip stage-chip");
  chip.type = "button";
  const mark = element("span", "chip-icon");
  mark.append(icon(KIND_ICONS.block));
  chip.append(mark, element("span", "chip-label", t("stage.blocks.add")));
  chip.addEventListener("click", () => {
    tool("block");
  });
  return chip;
}

/** A block turns about its center on the floor, or tips onto its side. */
function turnBlock(o: Block, vertical: boolean): void {
  const s: Vec3 = [...o.size];
  if (hasFront(o) && !vertical) turnFacing(o);
  if (vertical) {
    o.size = [s[0], s[2], s[1]];
    return;
  }
  o.size = [s[1], s[0], s[2]];
  const shift = (s[0] - s[1]) / 2;
  o.position = [round(Math.max(0, o.position[0] + shift)), round(Math.max(0, o.position[1] - shift)), o.position[2]];
}

function turnLight(l: Placed, vertical: boolean): void {
  if (l.path) {
    const first = links(l.path)[0] ?? [1, 0, 0];
    l.path = rotateChain(l.path, vertical ? tilt(first) : [0, 0, 1]);
  } else if (vertical) tip(l);
  else spin(l);
}

function act(d: string, text: string, run: () => void): HTMLButtonElement {
  const button = labeled(text, { before: d });
  button.addEventListener("click", () => {
    checkpoint();
    run();
    changed();
  });
  return button;
}

/** The turns and the straighten of the item, under its fields. `null` when the item takes none. */
function moves(item: Block | Placed): HTMLElement | null {
  const row = element("div", "stage-moves");
  const isLight = "device" in item;
  const flood = isLight && shape(item.device) === "flood";
  const turns = flood || (!isLight && !isCamera(item)) || (isLight && (item.path !== undefined || shape(item.device) === "lamp"));
  if (turns) {
    const run = (vertical: boolean) => (): void => {
      if (flood) turnFronts(item, vertical);
      else if (isLight) turnLight(item, vertical);
      else turnBlock(item, vertical);
    };
    row.append(act(SPIN, t("stage.turn.flat"), run(false)));
    // A screen, a piece of furniture and a round block stand upright.
    if (isLight || (kindOf(item) === "block" && !item.shape)) row.append(act(TIP, t(flood ? "stage.turn.tilt" : "stage.turn.up"), run(true)));
  }
  const chain = isLight ? chainOf(item.device) : null;
  if (isLight && item.path && chain) {
    row.append(
      act(STRAIGHT, t("stage.straighten"), () => {
        const start = item.path?.[0];
        if (start) item.path = lineUp(start, chain.units, chain.spacing, state.size);
      }),
    );
  }
  const length = isLight ? device(item.device)?.length : null;
  if (isLight && item.path && typeof length === "number") {
    row.append(
      act(STRAIGHT, t("stage.straighten"), () => {
        const start = item.path?.[0];
        if (start) item.path = straight(start, count(length), state.size);
      }),
    );
  }
  return row.childElementCount === 0 ? null : row;
}

function actions(item: Block | Placed, all: Fixture[]): HTMLElement {
  const row = element("div", "stage-actions");
  const isLight = "device" in item;
  if (isLight) {
    row.append(findButton(item.device));
    const others = swapMenu(item.device, all);
    if (others) row.append(others);
  }
  const remove = iconButton(TRASH, t(isLight ? "stage.light.remove" : "stage.block.delete"));
  remove.classList.add("stage-danger");
  remove.addEventListener("click", erase);
  row.append(remove);
  return row;
}

function blockFields(o: Block): HTMLElement[] {
  if (isScreen(o))
    return [
      triple(t("stage.position"), XYZ, o.position, (i, v) => {
        o.position[i] = Math.max(0, v);
      }),
      screenSize(o),
    ];
  return [
    ...kindFields(o),
    textField(t("stage.block.label"), o.label, "text", (v) => {
      o.label = v;
    }),
    textField(t("stage.block.color"), o.color, "color", (v) => {
      o.color = v;
    }),
    triple(t("stage.position"), XYZ, o.position, (i, v) => {
      o.position[i] = Math.max(0, v);
    }),
    // A tree takes its size from its trunk and its crown. A camera has a fixed size.
    ...(o.kind === "tree" || isCamera(o)
      ? []
      : [
          triple(t("stage.size"), XYZ, o.size, (i, v) => {
            o.size[i] = Math.max(0.01, v);
          }),
        ]),
  ];
}

/** One position per light of a chain, numbered from the controller. A place out of reach of a neighbour is refused. */
function chainFields(l: Placed, path: Vec3[], units: number, spacing: number): HTMLElement[] {
  return path.flatMap((joint, n) => [
    triple(t("stage.flood.light", { n: String(n + 1) }), XYZ, joint, (i, v) => {
      const next: Vec3 = [...joint];
      next[i] = Math.max(0, v);
      const moved = path.map((q, k): Vec3 => (k === n ? next : q));
      if (!valid(moved, units, spacing)) return;
      joint[i] = next[i];
      l.path = path;
    }),
    frontOrientation(l, n),
  ]);
}

function lightFields(l: Placed): HTMLElement[] {
  const chain = chainOf(l.device);
  if (l.path && chain && shape(l.device) === "flood") return chainFields(l, l.path, chain.units, chain.spacing);
  if (l.path) {
    // A change of the start moves every joint by the same amount.
    const path = l.path;
    const first = path[0] ?? [0, 0, 0];
    return [
      triple(t("stage.start"), XYZ, first, (i, v) => {
        const delta = v - (first[i] ?? 0);
        for (const p of path) p[i] = round((p[i] ?? 0) + delta);
      }),
    ];
  }
  const p = l.position ?? [0, 0, 0];
  const at = triple(t("stage.position"), XYZ, p, (i, v) => {
    p[i] = Math.max(0, v);
  });
  return shape(l.device) === "lamp" ? [at, lampOrientation(l)] : [at];
}

function inspector(all: Fixture[]): HTMLElement | null {
  const item = selected();
  if (!item) return null;
  const isLight = "device" in item;
  const fields = isLight ? lightFields(item) : blockFields(item);
  const head = element("div", "stage-section-head");
  head.append(backToRoom(), element("h2", "stage-section-title", isLight ? label(item.device) : kindName(kindOf(item))), actions(item, all));
  const box = element("section", "stage-section");
  box.append(head, ...fields);
  const turns = moves(item);
  if (turns) box.append(turns);
  return box;
}

function backToRoom(): HTMLButtonElement {
  const back = iconButton(BACK, t("stage.back"));
  back.addEventListener("click", () => {
    select(null);
  });
  return back;
}

function room(): HTMLElement {
  return section(
    t("stage.room"),
    triple(
      t("stage.size"),
      XYZ,
      state.size,
      (i, v) => {
        state.size[i] = v;
      },
      { min: 0.5 },
    ),
    outdoor(),
  );
}

function outdoor(): HTMLElement {
  const row = element("label", "stage-toggle");
  const text = element("span", "stage-field-name", t("stage.room.outdoor"));
  const button = toggle(state.outdoor, (on) => {
    checkpoint();
    state.outdoor = on;
    changed({ panel: false });
  }, t("stage.room.outdoor"));
  row.append(text, button);
  return row;
}

/** Draw the side again. A field that holds the focus keeps its section: a redraw would take the focus away. */
export function refresh(side: HTMLElement, all: Fixture[]): void {
  const focused = side.contains(document.activeElement) ? document.activeElement : null;
  const tile = focused instanceof HTMLInputElement && focused.type === "radio" ? focused : null;
  if (focused instanceof HTMLInputElement && !tile) return;
  const content = state.choosing ? [toPlace(all)] : state.selection ? [inspector(all)] : state.tool === "block" ? [blocksSection()] : [toPlace(all), room(), soundSection()];
  side.replaceChildren(...content.filter((node) => node !== null));
  // A tile that a redraw replaced gives the focus to its copy, for the arrow keys.
  const group = tile?.closest("[role=radiogroup]")?.getAttribute("aria-label") ?? null;
  if (tile && group !== null) side.querySelector<HTMLInputElement>(`[role=radiogroup][aria-label="${CSS.escape(group)}"] input[value="${CSS.escape(tile.value)}"]`)?.focus();
}
