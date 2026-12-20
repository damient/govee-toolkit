#!/usr/bin/env node
// The work list of the translations of Studio, and the writer of the language files. The `translator` agent runs it, so
// that it reads and writes no whole language file.
//
//   tools/locales.mjs todo [base]   the keys to add, change and delete, as JSON (base: main by default)
//   tools/locales.mjs apply <file>  merges {lang: {key: value}} into each file, deletes the removed keys, checks
//
// A key is "changed" for a language when its English value differs between `base` or HEAD and the working tree, and
// its translation does not: a second run after a translation finds nothing.

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const DIR = "apps/studio/src/assets/locales";
const ROOT = execFileSync("git", ["rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();
const path = (lang) => `${ROOT}/${DIR}/${lang}.json`;
const read = (lang) => JSON.parse(readFileSync(path(lang), "utf8"));
const languages = () => {
  const source = readFileSync(`${ROOT}/apps/studio/src/core/i18n.ts`, "utf8");
  const list = /LANGUAGES = \[([^\]]*)\]/.exec(source)?.[1] ?? "";
  return [...list.matchAll(/"([a-z]+)"/g)].map((m) => m[1]).filter((l) => l !== "en");
};
const at = (rev, lang = "en") => {
  try {
    return JSON.parse(execFileSync("git", ["show", `${rev}:${DIR}/${lang}.json`], { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }));
  } catch {
    return {};
  }
};
const PLACE = /\{[a-zA-Z_]+\}/g;
const BAD = /[\u2014\u2013\u2026\u201c\u201d\u201e\u00ab\u00bb]/;

function todo(base) {
  const en = read("en");
  const revs = [base, "HEAD"];
  const old = revs.map((rev) => at(rev));
  const work = {};
  for (const lang of languages()) {
    let file = {};
    try {
      file = read(lang);
    } catch {
      // A language with no file gets every key.
    }
    const before = revs.map((rev) => at(rev, lang));
    // The English changed since `rev`, and the translation is still the one of `rev`.
    const stale = (k) => old.some((o, i) => k in o && o[k] !== en[k] && before[i][k] === file[k]);
    const add = Object.keys(en).filter((k) => !(k in file) || stale(k));
    const remove = Object.keys(file).filter((k) => !(k in en));
    // The translations of the neighbor keys, so that the agent keeps the words of the file.
    const near = {};
    for (const k of add) {
      const prefix = k.split(".").slice(0, -1).join(".");
      for (const n of Object.keys(file).filter((x) => x.startsWith(prefix) && !add.includes(x) && x in en).slice(0, 4)) near[n] = file[n];
    }
    work[lang] = { add, remove, near };
  }
  const keys = [...new Set(Object.values(work).flatMap((w) => w.add))];
  const english = Object.fromEntries(keys.map((k) => [k, en[k]]));
  process.stdout.write(`${JSON.stringify({ english, languages: work }, null, 1)}\n`);
}

function apply(file) {
  const en = read("en");
  const patch = JSON.parse(readFileSync(file, "utf8"));
  let failed = false;
  for (const lang of languages()) {
    let current = {};
    try {
      current = read(lang);
    } catch {
      // A new language starts empty.
    }
    const merged = { ...current, ...patch[lang] };
    const out = {};
    const faults = [];
    for (const k of Object.keys(en)) {
      if (!(k in merged)) {
        faults.push(`missing ${k}`);
        continue;
      }
      out[k] = merged[k];
      const want = (en[k].match(PLACE) ?? []).sort().join();
      if ((merged[k].match(PLACE) ?? []).sort().join() !== want) faults.push(`placeholders ${k}`);
      if (BAD.test(merged[k])) faults.push(`character ${k}`);
    }
    writeFileSync(path(lang), `${JSON.stringify(out, null, 2)}\n`);
    failed ||= faults.length > 0;
    process.stdout.write(`${lang}: ${faults.length === 0 ? "PASS" : `FAIL ${faults.join(", ")}`}\n`);
  }
  process.exitCode = failed ? 1 : 0;
}

const [command, arg] = process.argv.slice(2);
if (command === "todo") todo(arg ?? "main");
else if (command === "apply" && arg) apply(arg);
else {
  process.stderr.write("usage: tools/locales.mjs todo [base] | apply <file>\n");
  process.exitCode = 2;
}
