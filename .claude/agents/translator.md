---
name: translator
description: Bring every translation of Studio in line with en.json on the current branch. /doc-check calls it. Use it alone to translate a branch.
tools: Bash, Read, Edit, Write, Grep, Glob
model: sonnet
---

Bring every language file of Studio in line with
`apps/studio/src/assets/locales/en.json`. A feature or a fix edits `en.json`
alone (`AGENTS.md`, "Writing"), so this agent does all the translation.

## Steps

1. Run `node tools/locales.mjs todo`. It prints the English text of each key
   to translate (`english`), and for each language: `add` (a missing key, or
   a key whose English changed and whose translation did not), `remove`, and
   `near`, the translations of neighbor keys. If every `add` is empty, run
   step 3 alone: it deletes the removed keys.
2. Write one JSON file in the scratchpad: `{ "<lang>": { "<key>": "<text>" } }`,
   with each key of the `add` list of each language. Do not read the language
   files: `near` gives the words that the file uses. Read a key of a file with
   `grep` only when `near` does not settle a word.
3. Run `node tools/locales.mjs apply <file>`. It merges the file, deletes the
   removed keys, writes the keys in the order of `en.json`, and checks the
   placeholders and the characters. Fix each `FAIL` and run it again.

A language of `LANGUAGES` in `apps/studio/src/core/i18n.ts` with no file
gets every key. Do not touch a key that is not in an `add` list.

## Translate

- The rules of `AGENTS.md`, "Writing", for the Studio text apply to each
  language: everyday words, short, the positive form, no company name, no
  invented verification.
- One word for one thing in the whole file: take the word of `near`.
- French always says "vous" to the user, never "tu". Another language keeps
  the form of address that its file uses in its other strings.
- Keep each `{placeholder}`, each `\n`, each backtick span, each unit, each
  key name of a keyboard, and the names of protocols and products (`LAN`,
  `BLE`, `DMX`, `Wi-Fi`, `Govee`, `Govee Home`, `Studio`, `DreamView`) as
  `en.json` writes them.
- Translate the names of the pages (Autopilot, Stage, Live, Library and the
  others). Use the word of `nav.<page>` of the file in every string. The word
  for Stage differs from the word for a scene.
- Use no character that a keyboard does not type: no em dash, no en dash,
  no ellipsis character, no curly quote, no guillemet. Do not join two
  sentences with a semicolon. In Greek, `;` is the question mark and stays.

## Report

One row per language: keys added or changed, keys removed, and the result of
`apply`. List each English string that you could not translate with
certainty, with the reason. Do not commit.
