import type { Block, Fixture, Placed, Vec3 } from "../../../core/stage.ts";
import { label, round, select, selected, shape, state } from "./model.ts";
import { choose, lightList } from "./pick.ts";
import { chainOf, valid } from "./flood.ts";
import { erase, tool } from "./keys.ts";
import { textField, triple } from "./fields.ts";
import { moves } from "./moves.ts";
import { XYZ } from "./marks.ts";
import { group } from "../../../components/line/line.ts";
import { isScreen, screenSize } from "./screen.ts";
import { kindOf } from "./furniture.ts";
import { kindFields } from "./kinds.ts";
import { isCamera } from "./camera.ts";
import { blocksSection } from "./next.ts";
import { kindName } from "./widgets.ts";
import { findButton, swapMenu } from "./swap.ts";
import { soundSection } from "./audio.ts";
import { frontOrientation, lampOrientation } from "./orient.ts";
import { BACK, BULB, CLOSE, PLUS, TRASH, icon } from "../../../components/icon/icon.ts";
import { KIND_ICONS } from "./tiles.ts";
import { element } from "../../../core/dom.ts";
import { familyIcon } from "../../../components/family/family.ts";
import { help } from "../../../components/help/help.ts";
import { floor, outdoor } from "./ground.ts";
import { iconButton } from "../../../components/button/button.ts";
import { t } from "../../../core/i18n.ts";
import { traceable } from "./trace/keep.ts";
import { shapeTiles } from "./trace/start.ts";
import { drawingGroup } from "./drawing.ts";
import { endDrawing } from "./draw.ts";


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
  if (state.devices.length === 0) list.append(lightsChip());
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
    // A strip that the user starts to place can take its shape from a drawing or a photo.
    if (state.placing === d.id && traceable(d.id)) list.append(shapeTiles(d.id));
  }
  box.append(list);
  if (state.devices.length > 0 && loose.length === 0) box.append(element("p", "stage-quiet", t("stage.place.done")));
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

/** A room with no light shows this chip after the block chip. */
function lightsChip(): HTMLButtonElement {
  const chip = element("button", "chip stage-chip");
  chip.type = "button";
  const mark = element("span", "chip-icon");
  mark.append(icon(BULB));
  chip.append(mark, element("span", "chip-label", t("stage.place.choose")));
  chip.addEventListener("click", () => {
    choose(true);
  });
  return chip;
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

/** The name, the look of the block, its place, then the options of its type. */
function blockFields(o: Block): HTMLElement[] {
  const at = triple(t("stage.position"), XYZ, o.position, (i, v) => {
    o.position[i] = Math.max(0, v);
  });
  const turns = moves(o);
  // A screen keeps its type and takes its size from its diagonal. A tree takes its size from its trunk and its crown. A camera has a fixed size.
  const size =
    isScreen(o) || o.kind === "tree" || isCamera(o)
      ? []
      : [
          triple(t("stage.size"), XYZ, o.size, (i, v) => {
            o.size[i] = Math.max(0.01, v);
          }),
        ];
  const place = group({ title: t("stage.group.place"), actions: turns ? [turns] : [] }, at, ...size);
  if (isScreen(o)) return [place, group(t("stage.kind"), ...screenSize(o))];
  const { head, options } = kindFields(o);
  const color = textField(t("stage.block.color"), o.color, "color", (v) => {
    o.color = v;
  });
  return [
    textField(t("stage.block.label"), o.label, "text", (v) => {
      o.label = v;
    }),
    group(t("stage.group.block"), ...head, color),
    place,
    ...(options.length > 0 ? [group(kindName(kindOf(o)), ...options)] : []),
  ];
}

/** One group per light of a chain, numbered from the controller. A place out of reach of a neighbour is refused. */
function chainFields(l: Placed, path: Vec3[], units: number, spacing: number): HTMLElement[] {
  return path.map((joint, n) =>
    group(
      t("stage.flood.light", { n: String(n + 1) }),
      triple(t("stage.position"), XYZ, joint, (i, v) => {
        const next: Vec3 = [...joint];
        next[i] = Math.max(0, v);
        const moved = path.map((q, k): Vec3 => (k === n ? next : q));
        if (!valid(moved, units, spacing)) return;
        joint[i] = next[i];
        l.path = path;
      }),
      frontOrientation(l, n),
    ),
  );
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

/** The moves of the light sit in the title of its placement. Each light of a chain has a group of its own below. */
function lightGroups(l: Placed): HTMLElement[] {
  const drawing = state.drawing?.id === l.device ? drawingGroup() : null;
  if (drawing) return [drawing];
  const turns = moves(l);
  const heading = { title: t("stage.group.place"), actions: turns ? [turns] : [] };
  const rows = lightFields(l);
  if (traceable(l.device)) rows.push(shapeTiles(l.device));
  return l.path && chainOf(l.device) && shape(l.device) === "flood" ? [group(heading), ...rows] : [group(heading, ...rows)];
}

function inspector(all: Fixture[]): HTMLElement | null {
  // A light that the user starts to draw from the list to place has no placement yet.
  const item = selected() ?? (state.drawing ? { device: state.drawing.id } : undefined);
  if (!item) return null;
  const isLight = "device" in item;
  const fields = isLight ? lightGroups(item) : blockFields(item);
  const head = element("div", "stage-section-head");
  head.append(backToRoom(), element("h2", "stage-section-title", isLight ? label(item.device) : kindName(kindOf(item))), actions(item, all));
  const box = element("section", "stage-section");
  box.append(head, ...fields);
  return box;
}

function backToRoom(): HTMLButtonElement {
  const back = iconButton(BACK, t("stage.back"));
  back.addEventListener("click", () => {
    endDrawing();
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
    floor(),
    outdoor(),
  );
}

/** What the side shows: a change of it redraws the side, also while a field holds the focus. */
const shown = new WeakMap<HTMLElement, string>();

/** Draw the side again. A field that holds the focus keeps its section while the side shows the same item: a redraw would take the focus away. */
export function refresh(side: HTMLElement, all: Fixture[]): void {
  const kind = state.drawing ? "draw" : state.choosing ? "choose" : state.selection ? "item" : state.tool === "block" ? "blocks" : "room";
  const key = JSON.stringify([kind, state.selection, state.placing]);
  const same = shown.get(side) === key;
  shown.set(side, key);
  const focused = side.contains(document.activeElement) ? document.activeElement : null;
  const tile = focused instanceof HTMLInputElement && focused.type === "radio" ? focused : null;
  if (same && focused instanceof HTMLInputElement && !tile) return;
  const content = kind === "draw" || kind === "item" ? [inspector(all)] : kind === "choose" ? [toPlace(all)] : kind === "blocks" ? [blocksSection()] : [toPlace(all), room(), soundSection()];
  side.replaceChildren(...content.filter((node) => node !== null));
  // A tile that a redraw replaced gives the focus to its copy, for the arrow keys.
  const radios = tile?.closest("[role=radiogroup]")?.getAttribute("aria-label") ?? null;
  if (tile && radios !== null) side.querySelector<HTMLInputElement>(`[role=radiogroup][aria-label="${CSS.escape(radios)}"] input[value="${CSS.escape(tile.value)}"]`)?.focus();
}
