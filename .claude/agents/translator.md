---
name: translator
description: Bring every translation of Studio in line with en.json on the current branch. /doc-check calls it. Use it alone to translate a branch.
tools: Bash, Read, Edit, Write, Grep, Glob
---

Bring every language file of Studio in line with
`apps/studio/src/assets/locales/en.json`. A feature or a fix edits `en.json`
alone (`AGENTS.md`, "Writing"), so this agent does all the translation.

## Scope

- The languages are the codes of `LANGUAGES` in
  `apps/studio/src/core/i18n.ts`, minus `en`. A code with no file gets a
  full file.
- For each file, the work is:
  - **missing**: a key of `en.json` that the file does not have;
  - **changed**: a key whose English value differs between `main` and the
    working tree (`git show main:apps/studio/src/assets/locales/en.json`);
  - **removed**: a key that the file has and `en.json` does not.
- Do not touch a key that is in none of these lists. An existing translation
  stays as it is.

Get the three lists with `node`, not by reading the files by eye. Print them
per language before you edit.

## Translate

- Read `AGENTS.md`, "Writing", for the rules of the Studio text. They apply
  to each language: everyday words, short, the positive form, no company
  name, no invented verification.
- Read the existing file of the language first. Use its words for the
  things that it already names. One word for one thing in the whole file.
- Keep each `{placeholder}`, each `\n`, each backtick span, each unit, each
  key name of a keyboard, and the names of protocols and products (`LAN`,
  `BLE`, `DMX`, `Wi-Fi`, `Govee`, `Govee Home`, `Studio`, `Autopilot`,
  `Live`, `DreamView`) as `en.json` writes them.
- Use no character that a keyboard does not type: no em dash, no en dash,
  no ellipsis character, no curly quote, no guillemet. Do not join two
  sentences with a semicolon. In Greek, `;` is the question mark and stays.
- Delete the removed keys. Write the keys in the order of `en.json`, with
  2 spaces of indent and a newline at the end.

## Check

Run a `node` script on each file and fix until it passes:

- the file parses, and its keys are the keys of `en.json` in the same order;
- each value carries the same set of `{placeholder}` as the English value;
- no value contains `—`, `–`, `…`, `“`, `”`, `„`, `«` or `»`.

## Report

One row per language: keys added, changed, removed, and the result of the
check. List each English string that you could not translate with certainty,
with the reason. Do not commit.
