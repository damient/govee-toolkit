#!/usr/bin/env python3
"""Refresh `docs/lan-supported-devices.json` from the list of the WLAN guide.

Usage:
  tools/fetch-lan-list.py            rewrite the JSON file and the table of the page
  tools/fetch-lan-list.py --check    exit 1 when the list changed, write nothing
  tools/fetch-lan-list.py --market GB

The guide page reads its list from the endpoint below. The script prints the
models that the list adds, removes or moves to another category.

A model that the file already holds keeps its name and its category: those are
cleaned by hand. A new model gets its name with the spaces collapsed, the
full-width brackets replaced, a leading length moved to the end, as "(5m)",
a leading size in inches moved to the end in centimeters, as "(15cm)", and a
leading pack count moved to the end, as "(2 Pack)". The color tag of a
segmented model (RGBIC, RGBICW, RGBICWW, RGBWIC, RGBIC+W) moves after the
product name, before a "with" or "for" clause and a bracket. A connector word
("with", "by") is in lower case, and each other word before a "for" clause or a
bracket starts with a capital. A new model that shares its name with another
one is marked with "!": give each one its length or size by hand. A new
category takes the spelling of an existing one that differs only in case.

The list files a model that is no longer sold under "Discontinued", in place
of its category. The script gives such a model the category that its name
names, and keeps "Discontinued" when no rule matches.

A model whose name holds a word of `OWN_CATEGORIES` takes that category,
whatever the list files it under.
"""

import argparse
import datetime
import json
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "docs/lan-supported-devices.json"
ENDPOINT = "https://app2.govee.com/bff-app/v1/user/guide/device/info?market={market}"
DISCONTINUED = "Discontinued"

# Each category is one that the list uses for a model that is still sold.
CATEGORY_WORDS: list[tuple[list[str], str]] = [
    ([r"\bceiling\b"], "Ceiling Light"),
    ([r"\bprojector\b"], "Projector Light"),
    ([r"\bstring\b"], "String Lights"),
    ([r"\bbulb\b"], "LED Bulbs"),
    ([r"\bfloor lamp\b"], "Floor Lamps"),
    ([r"\btable lamp\b"], "Table Lamps"),
    ([r"\blight bars?\b"], "Table Lamps"),
    ([r"\b(glide|panels?|wall)\b"], "Wall Lights"),
    ([r"\b(flood|spot|path|ground)\s?lights?\b"], "Landscape Lighting"),
    ([r"\brgbicw?\b", r"\b(strip|\d+m)\b"], "RGBIC Strip Lights"),
    ([r"\bstrip\b"], "Strip Lights"),
]


def fetch(market: str) -> dict[str, dict[str, str]]:
    """The models of the list, by SKU, with their raw name and category."""
    with urllib.request.urlopen(ENDPOINT.format(market=market), timeout=30) as reply:
        body = json.load(reply)
    if body.get("status") != 200:
        sys.exit(f"the endpoint answered {body.get('status')}: {body.get('message')}")
    models: dict[str, dict[str, str]] = {}
    for group in body["data"]:
        for entry in group["categoryList"]:
            models[entry["nodeSku"]] = {
                "name": entry["nodeName"],
                "category": group["name"],
            }
    if not models:
        sys.exit("the endpoint answered an empty list")
    return models


LENGTH = re.compile(r"^(Govee )?((?:\d+(?:\.\d+)?\*)?\d+(?:\.\d+)?m) (.+)$")
INCHES = re.compile(r"^(Govee )?(\d+(?:\.\d+)?) ?inch (.+)$", re.IGNORECASE)
PACK = re.compile(r"^(Govee )?(\d+) ?Pack (.+)$", re.IGNORECASE)


def clean(text: str) -> str:
    """Collapses the spaces, replaces the full-width brackets, and moves a
    leading length to the end of the name, as "(5m)", a leading size in
    inches, as "(15cm)", and a leading pack count, as "(2 Pack)"."""
    text = text.replace("\uff08", " (").replace("\uff09", ") ")
    text = re.sub(r"\s*\(\s*", " (", text)
    text = re.sub(r"\s*\)", ")", text)
    text = LENGTH.sub(r"\1\3 (\2)", " ".join(text.split()))
    text = INCHES.sub(
        lambda m: f"{m[1] or ''}{m[3]} ({round(float(m[2]) * 2.54)}cm)", text
    )
    return PACK.sub(r"\1\3 (\2 Pack)", text)


def model_name(text: str) -> str:
    """The name of a new model: `clean`, then the order and the case of the words."""
    return case(tag_last(clean(text)))


# The color tag of a segmented model, which the list writes first.
TAG = re.compile(r" (RGBIC\+W|RGBICWW|RGBICW|RGBWIC|RGBIC) ")
# Where the product name ends: a "with" or "for" clause, or a bracket.
TAIL = re.compile(r" (?:with|for) | \(|$", re.IGNORECASE)
SMALL = {"with", "for", "by", "x", "and", "of", "in", "to", "the", "a"}


def tag_last(text: str) -> str:
    """Moves the color tag after the product name: "RGBIC LED Strip Light
    with Alexa (5m)" becomes "LED Strip Light RGBIC with Alexa (5m)"."""
    text = f" {text}"
    match = TAG.search(text)
    if not match:
        return text[1:]
    rest = text[: match.start()] + text[match.end() - 1 :]
    at = TAIL.search(rest, match.start()).start()
    return f"{rest[:at]} {match[1]}{rest[at:]}"[1:]


def case(text: str) -> str:
    """Writes a connector word in lower case and every other word with a
    capital, up to a "for" clause or a bracket, which keep their case."""
    words = text.split(" ")
    for i, word in enumerate(words):
        if word.startswith("(") or word.lower() == "for":
            break
        if word.lower() in SMALL:
            words[i] = word.lower()
        elif word[:1].islower():
            words[i] = word[:1].upper() + word[1:]
    return " ".join(words)


OWN_CATEGORIES: list[tuple[str, str]] = [
    (r"\bcurtain\b", "Curtain Lights"),
]


def categorize(name: str, category: str) -> str:
    """The category that the repository gives a model, else the category of a
    discontinued model, guessed from its name."""
    for word, own in OWN_CATEGORIES:
        if re.search(word, name, re.IGNORECASE):
            return own
    if category != DISCONTINUED:
        return category
    for words, guess in CATEGORY_WORDS:
        if all(re.search(w, name, re.IGNORECASE) for w in words):
            return guess
    return category


def merge(
    old: list[dict[str, str]], fresh: dict[str, dict[str, str]]
) -> list[dict[str, str]]:
    known = {m["sku"]: m for m in old}
    spelling = {m["category"].lower(): m["category"] for m in old}
    models = []
    for sku in sorted(fresh):
        category = categorize(clean(fresh[sku]["name"]), clean(fresh[sku]["category"]))
        if sku in known and clean(known[sku]["category"]).lower() == category.lower():
            models.append(known[sku])
            continue
        category = spelling.get(category.lower(), category)
        name = known[sku]["name"] if sku in known else model_name(fresh[sku]["name"])
        models.append({"sku": sku, "name": name, "category": category})
    return models


def report(old: list[dict[str, str]], new: list[dict[str, str]]) -> bool:
    before = {m["sku"]: m for m in old}
    after = {m["sku"]: m for m in new}
    lines = [
        f"+ {s}  {after[s]['name']}  ({after[s]['category']})"
        for s in sorted(after.keys() - before.keys())
    ]
    lines += [
        f"- {s}  {before[s]['name']}" for s in sorted(before.keys() - after.keys())
    ]
    lines += [
        f"~ {s}  {before[s]['category']} -> {after[s]['category']}"
        for s in sorted(before.keys() & after.keys())
        if before[s]["category"] != after[s]["category"]
    ]
    print("\n".join(lines) if lines else "no change", flush=True)
    # The list gives one name to several lengths or sizes of a product. The
    # product page gives the one that tells them apart. An H and an R model of
    # one number are one product.
    for sku in sorted(after.keys() - before.keys()):
        twins = [
            s
            for s in after
            if s[1:] != sku[1:] and after[s]["name"] == after[sku]["name"]
        ]
        if twins:
            print(f"! {sku}  shares its name with {', '.join(twins)}", flush=True)
    return bool(lines)


def write(document: dict) -> None:
    text = json.dumps(document, indent=2, ensure_ascii=False)
    # One model per line, so that a diff names the models that changed.
    text = re.sub(
        r"\{\n\s+(\"sku\": [^\n]+)\n\s+(\"name\": [^\n]+)\n"
        r"\s+(\"category\": [^\n]+)\n\s+\}",
        r"{ \1 \2 \3 }",
        text,
    )
    LIST.write_text(text + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--check", action="store_true", help="exit 1 when the list changed"
    )
    parser.add_argument(
        "--market", default="US", help="the market the endpoint answers for"
    )
    args = parser.parse_args()

    document = json.loads(LIST.read_text(encoding="utf-8"))
    models = merge(document["models"], fetch(args.market))
    changed = report(document["models"], models)
    if args.check:
        sys.exit(1 if changed else 0)

    # The date moves on a run with no change too: it records the last read.
    document["models"] = models
    document["retrieved"] = datetime.datetime.now(datetime.UTC).date().isoformat()
    write(document)
    subprocess.run(
        ["cargo", "run", "-q", "-p", "xtask", "--", "lan"],
        cwd=ROOT / "packages/rust",
        check=True,
    )


if __name__ == "__main__":
    main()
