import { mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import * as esbuild from "esbuild";

const root = import.meta.dirname;
const bin = join(root, "com.gvetk.studio.sdPlugin/bin");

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
await writeFile(join(bin, "THIRD-PARTY.txt"), await licenses(Object.keys(metafile.inputs)));
