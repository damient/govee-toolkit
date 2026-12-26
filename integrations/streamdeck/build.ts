import { mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import * as esbuild from "esbuild";

import { drawIcons } from "./icons.ts";
import { isObject, objects } from "./src/studio/json.ts";

const root = import.meta.dirname;
const plugin = join(root, "com.gvetk.studio.sdPlugin");
const bin = join(plugin, "bin");
const icons = join(root, "../../apps/studio/src/components/icon");
const studioIcons = join(icons, "icon.ts");

type Texts = Record<string, Record<string, unknown>>;

/** The texts of the settings pane, by language. */
async function translations(): Promise<Texts> {
  const files = (await readdir(plugin)).filter((name) => /^[a-z]{2}\.json$/u.test(name) && name !== "en.json");
  const texts = files.toSorted().map(async (name) => {
    const file: unknown = JSON.parse(await readFile(join(plugin, name), "utf8"));
    if (!isObject(file) || !isObject(file["Localization"])) throw new Error(`${name}: no Localization`);
    return [name.slice(0, 2), file["Localization"]] as const;
  });
  return Object.fromEntries(await Promise.all(texts));
}

/** The Marketplace lists the languages that have a file, so English needs one too. */
async function english(texts: Texts): Promise<string> {
  const manifest: unknown = JSON.parse(await readFile(join(plugin, "manifest.json"), "utf8"));
  if (!isObject(manifest)) throw new Error("no manifest");
  const actions = objects(manifest["Actions"]).map(({ UUID, Name, Tooltip, States }) => {
    const states = objects(States).filter((state) => state["Name"] !== undefined);
    return [UUID, { Name, Tooltip, ...(states.length > 0 && { States: states.map((state) => ({ Name: state["Name"] })) }) }] as const;
  });
  const keys = Object.keys(Object.values(texts)[0] ?? {}).map((text) => [text, text] as const);
  const { Name, Description } = manifest;
  return JSON.stringify({ Name, Description, ...Object.fromEntries(actions), Localization: Object.fromEntries(keys) }, null, 2);
}

/** The license of each package that the bundle carries. */
async function licenses(inputs: string[]): Promise<string> {
  const folders = new Set(inputs.flatMap((input) => /^(?:.*\/)?node_modules\/(?:@[^/]+\/)?[^/]+/u.exec(input)?.[0] ?? []));
  const texts = [...folders].toSorted().map(async (folder) => {
    const file = (await readdir(join(root, folder))).find((name) => /^licen[cs]e/iu.test(name));
    if (file === undefined) throw new Error(`${folder}: no license file`);
    return `${folder.slice(folder.lastIndexOf("node_modules/") + 13)}\n\n${await readFile(join(root, folder, file), "utf8")}`;
  });
  return (await Promise.all(texts)).join("\n----\n\n");
}

await rm(bin, { recursive: true, force: true });
await mkdir(bin, { recursive: true });
const { metafile } = await esbuild.build({
  absWorkingDir: root,
  entryPoints: ["src/plugin.ts"],
  outfile: join(bin, "plugin.js"),
  bundle: true,
  minify: true,
  metafile: true,
  platform: "node",
  target: "node24",
  format: "esm",
  // `ws` is CommonJS and requires the modules of Node.
  banner: { js: 'import { createRequire } from "node:module"; const require = createRequire(import.meta.url);' },
});
await writeFile(join(bin, "package.json"), '{ "type": "module" }\n');
const texts = await translations();
// A page of a file cannot read a JSON file.
await writeFile(join(plugin, "ui/strings.js"), `globalThis.STRINGS = ${JSON.stringify(texts)};\n`);
await writeFile(join(plugin, "en.json"), await english(texts));
await drawIcons(join(plugin, "imgs/actions"), [studioIcons, join(icons, "pages.ts")]);
// The icon of a Stage scene carries a license notice.
const notices = (await readFile(studioIcons, "utf8")).match(/(?<=\/\*!\n)[\s\S]*?(?=\n \*\/)/gu) ?? [];
const parts = [await licenses(Object.keys(metafile.inputs)), ...notices.map((notice) => `${notice.replaceAll(/^ \* ?/gmu, "")}\n`)];
await writeFile(join(bin, "THIRD-PARTY.txt"), parts.join("\n----\n\n"));
