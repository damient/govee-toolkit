// The invented names of the fixtures in the language of Studio, from `names.json`.
// A key can hold `{n}` (a number) or `{x}` (a name that is itself translated).

import { readFileSync } from "node:fs";
import { join } from "node:path";

const TABLE: unknown = JSON.parse(readFileSync(join(import.meta.dirname, "names.json"), "utf8"));

type Rule = { match: RegExp; to: string } | { exact: string; to: string };

function rules(language: string): Rule[] {
  const table: unknown = typeof TABLE === "object" && TABLE !== null ? Reflect.get(TABLE, language) : undefined;
  if (typeof table !== "object" || table === null) return [];
  return Object.entries(table).flatMap(([from, to]): Rule[] => {
    if (typeof to !== "string") return [];
    if (!from.includes("{")) return [{ exact: from, to }];
    const pattern = from.replaceAll(/[.*+?^$()|[\]\\]/gu, "\\$&").replace("{n}", "(?<n>\\d+)").replace("{x}", "(?<x>.+)");
    return [{ match: new RegExp(`^${pattern}$`, "u"), to }];
  });
}

const cache = new Map<string, Rule[]>();

function name(text: string, list: Rule[]): string {
  for (const rule of list) {
    if ("exact" in rule) {
      if (rule.exact === text) return rule.to;
      continue;
    }
    const found = rule.match.exec(text);
    if (found?.groups === undefined) continue;
    const { n = "", x = "" } = found.groups;
    return rule.to.replace("{n}", n).replace("{x}", name(x, list));
  }
  return text;
}

/** `value` with each string that the table names in `language`. Keys stay as they are. */
export function translate(value: unknown, language: string): unknown {
  if (language === "en") return value;
  let list = cache.get(language);
  if (list === undefined) {
    list = rules(language);
    cache.set(language, list);
  }
  const walk = (item: unknown): unknown => {
    if (typeof item === "string") return name(item, list);
    if (Array.isArray(item)) return item.map((entry) => walk(entry));
    if (typeof item === "object" && item !== null) return Object.fromEntries(Object.entries(item).map(([key, v]) => [key, walk(v)]));
    return item;
  };
  return walk(value);
}
