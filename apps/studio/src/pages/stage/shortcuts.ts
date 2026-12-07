// The list of the keys of Stage, in a modal. The "?" key and the help button
// of the title open it.

import { HELP } from "../../components/icon/icon.ts";
import { ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { iconButton } from "../../components/button/button.ts";
import { t } from "../../core/i18n.ts";

/** One shortcut: the combinations of keys that do it, then what it does. */
type Shortcut = [string[][], string];

interface Group {
  title: string;
  items: Shortcut[];
}

const MAC = /Mac|iPhone|iPad/u.test(navigator.userAgent);

/** The name of a key of a combination. `mod` is Cmd on a Mac and Ctrl elsewhere. */
function keyName(key: string): string {
  const names: Record<string, string> = {
    mod: MAC ? "Cmd" : "Ctrl",
    alt: MAC ? "Option" : "Alt",
    shift: "Shift",
    esc: "Esc",
    space: t("stage.key.space"),
    delete: t("stage.key.delete"),
    home: t("stage.key.home"),
    end: t("stage.key.end"),
    drag: t("stage.key.drag"),
    wheel: t("stage.key.wheel"),
    dblclick: t("stage.key.dblclick"),
  };
  return names[key] ?? key.toUpperCase();
}

function combo(keys: string[]): HTMLElement {
  const box = element("span", "stage-keys-combo");
  for (const [index, key] of keys.entries()) {
    if (index > 0) box.append("+");
    box.append(element("kbd", "", keyName(key)));
  }
  return box;
}

function list(groups: Group[]): HTMLElement {
  const root = element("div", "stage-keys");
  for (const group of groups) {
    const section = element("section", "stage-keys-group");
    const rows = element("dl", "");
    for (const [combos, text] of group.items) {
      const keys = element("dt", "");
      keys.append(...combos.map((c) => combo(c)));
      rows.append(keys, element("dd", "", text));
    }
    section.append(element("h3", "", group.title), rows);
    root.append(section);
  }
  return root;
}

const history = (): Shortcut[] => [
  [[["mod", "s"]], t("stage.keys.save")],
  [[["mod", "z"]], t("stage.undo")],
  [[["mod", "shift", "z"]], t("stage.redo")],
];

export function sceneShortcuts(): Group[] {
  return [
    {
      title: t("stage.keys.play"),
      items: [
        [[["space"]], t("stage.keys.toggle")],
        [[["←"], ["→"]], t("stage.keys.frame")],
        [[["shift", "←"], ["shift", "→"]], t("stage.keys.second")],
        [[["↑"], ["↓"]], t("stage.keys.edge")],
        [[["home"], ["end"]], t("stage.keys.ends")],
      ],
    },
    {
      title: t("stage.keys.edit"),
      items: [
        ...history(),
        [[["mod", "c"]], t("stage.keys.copy")],
        [[["mod", "x"]], t("stage.keys.cut")],
        [[["mod", "v"]], t("stage.keys.paste")],
        [[["mod", "d"]], t("stage.keys.duplicate")],
        [[["alt", "drag"]], t("stage.keys.copydrag")],
        [[["mod", "b"]], t("stage.keys.split")],
        [[["delete"]], t("stage.layer.delete")],
        [[["esc"]], t("stage.keys.deselect")],
      ],
    },
    {
      title: t("stage.keys.timeline"),
      items: [
        [[["n"]], t("stage.keys.magnet")],
        [[["mod", "drag"]], t("stage.keys.free")],
        [[["mod", "="], ["mod", "-"]], t("stage.keys.zoom")],
        [[["wheel"]], t("stage.keys.wheel")],
        [[["shift", "wheel"]], t("stage.keys.scroll")],
        [[["shift", "z"]], t("stage.keys.fit")],
        [[["dblclick"]], t("stage.keys.rename")],
        [[["drag"]], t("stage.keys.reorder")],
      ],
    },
  ];
}

export function layoutShortcuts(): Group[] {
  return [
    {
      title: t("stage.keys.layout"),
      items: [
        [[["v"]], t("stage.keys.select")],
        [[["b"]], t("stage.keys.block")],
        [[["q"], ["e"]], t("stage.keys.turn")],
        [[["f"]], t("stage.keys.fitroom")],
        [[["shift", "drag"]], t("stage.keys.lift")],
        [[["alt", "drag"]], t("stage.keys.grid")],
      ],
    },
    {
      title: t("stage.keys.edit"),
      items: [
        ...history(),
        [[["mod", "d"]], t("stage.keys.object")],
        [[["delete"]], t("stage.keys.remove")],
        [[["esc"]], t("stage.keys.deselect")],
      ],
    },
  ];
}

let open = false;

async function show(groups: Group[]): Promise<void> {
  if (open) return;
  open = true;
  await ask({ title: t("stage.keys.title"), content: list(groups), outside: true, actions: [{ label: t("modal.close"), value: null, primary: true }] });
  open = false;
}

/** The help button of the title. "?" out of a field opens the list too. */
export function shortcutsButton(groups: () => Group[], signal: AbortSignal): HTMLButtonElement {
  const button = iconButton(HELP, t("stage.keys.button"));
  button.addEventListener("click", () => {
    void show(groups());
  });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "?" || event.metaKey || event.ctrlKey) return;
    if (event.target instanceof Element && event.target.closest("input, select, textarea, [contenteditable], dialog")) return;
    event.preventDefault();
    void show(groups());
  }, { signal });
  return button;
}
