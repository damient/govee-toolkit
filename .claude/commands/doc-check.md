---
description: Check the current branch's docs and comments against the code, then clean up what drifted
allowed-tools: Bash, Read, Edit, Write, Glob, Grep, Agent
---

Check the documentation and the comments on the current branch against the code
they describe, then fix what is wrong.

Arguments: $ARGUMENTS — a path or a doc name narrows the check to it. With no
argument, check everything the branch touched.

## Scope

`git diff --stat main...HEAD` for the files the branch changed, and
`git diff main...HEAD` for what changed in them. Docs the branch did not touch
are in scope too when the branch changed the code they describe.

## Check

**1. Docs against code.** For every claim in `README.md`, `AGENTS.md`,
`docs/**` and `tools/README.md` that the branch's code touches: is it still
true? Names, paths, feature flags, commands, exit codes, file layout, what is
implemented and what is not. Verify against the code — never assume the doc is
right because it reads well.

**2. Code with no doc.** Something the branch added that `AGENTS.md`'s "Where
things go" table places in a doc, and which is not there: a new command, a new
tool script, a new cargo feature, a device file field, a protocol detail. Note
it; do not invent the missing content beyond what the code states.

**3. Comments and doc comments.** This is an audit, not a skim. Enumerate
every comment the branch added or changed — `//`, `///` and `//!` alike, and
the `#` comments in `devices/*.yaml`, `tools/*.sh` and the workflows, and the
`/* */` and `/** */` comments in TypeScript and CSS — and rule on each one.
This command gets the list:

```bash
git diff main...HEAD -U0 -- ':!*.md' | grep -nE '^\+\s*(//|#( |$)|/\*|\*( |/|$))'
```

The pattern leaves out a Rust attribute (`#[derive]`, `#![allow]`), which is
code, and the `:!*.md` pathspec leaves out a Markdown heading. A comment is
one unit with its continuation lines, not one line at a time.

A comment survives only by carrying something the code cannot state itself.
Name which one, per comment:

- a constraint the compiler does not enforce — an ordering, an invariant, a
  protocol rule, a reason a lock or an `await` sits exactly there;
- a measured value, with what it was measured on;
- a trap — what breaks if the obvious edit is made, why the slow or ugly form
  is the right one, why the tempting simplification is wrong;
- a pointer that saves a search — `docs/protocol/lan.md` 2.1, a device file
  field, an RFC;
- for `///` and `//!`: what a caller must know to use the item correctly —
  the errors it returns, the units, what it does not do.

Nothing else survives. Delete, do not reword:

- restatement — the comment says what the next line says in prose;
- a heading over code that names itself (`// Parse the reply`, `// Helpers`);
- narration of the obvious control flow (`// loop over devices`);
- a `///` on a **private** item that expands its name into a sentence
  (`/// Returns the cache path.` over `fn cache_path`);
- filler and framing — "simply", "just", "nice", "elegant", "robust",
  "powerful", "carefully", "of course";
- a comment that is true of the whole file repeated on each item;
- a commented-out line of code. If it is a real alternative, say so in one
  line; otherwise it goes;
- **detail the reader can read off the thing itself.** A comment that spells
  out a value, a threshold, a field list, a token grammar or a step order that
  the code, the device file or `devices/schema.yaml` states next to it is over
  specific. The same holds for prose that walks through a mechanism the reader
  has open in front of them. A number earns its place only where it is
  measured, and then it goes in the device file with what it was measured on —
  never a second time in the code.

**The over-specific test.** For each fact in a comment or a doc, ask where
that fact lives. If it lives in the code, the device file, the schema or
another document, **delete it here** — and delete it outright: do not leave a
pointer behind in its place. A cross-reference survives only where it saves a
real search on its own, which is rare on a fact the reader is already looking
at. If the fact lives nowhere else, keep it.

Where two documents state one fact, the owner keeps it and the other one cuts
it: `docs/protocol/*.md` owns the wire, `devices/*.yaml` owns what one unit
did, `devices/schema.yaml` owns the two mini-languages, `docs/modes.md` owns
the mode rules, and a doc comment owns what a caller cannot see from the
signature.

**Exempt from the test:** a device file's `verified:` block and its
`measurements:`, which are the record of what somebody exercised; and the usage
text a script prints as its own `--help`.

**A family entry takes no `notes:` unless it has a fact to give.** In
`devices/families/*.yaml`, `notes:` is optional and empty is the right answer
more often than not. A cross-reference to `docs/protocol/*.md` is not a fact:
the family's `description:` already points at the page, and the note is what
`catalog.json` and `describe --json` carry to a reader who has no repository.
Delete a family note that only restates the layout, the entry name or a
section number; keep one that carries a trap, a unit or a bound. What one unit
answered never goes there — that is the device file's `overrides:` or
`verified:`.

**The `missing_docs` exception.** `packages/rust` sets `missing_docs = "warn"`
and `qa.sh` runs with `-D warnings`, so every public item must carry a `///`:
there, the rule is not deletion but payload. Make it say what the signature
cannot — the errors, the units, the ordering, what the item does not do. When
an item genuinely has nothing beyond its name, one short line is the lint's
price; never a paragraph, and never the same sentence the type above it
already carries.

Then compress what survives. A kept comment states its fact and stops: no
preamble, no restating the mechanism the reader is looking at, no second
sentence that repeats the first with different words. Two comments a few lines
apart making one point become one comment. A three-line comment that carries
one clause becomes one line.

The same applies to prose. In every doc the branch touched, cut the sentence
that repeats the previous one, the paragraph that re-explains a rule stated in
its own document, and the adjective that adds no fact. Two documents saying the
same thing means one of them owns it and the other links to it — `AGENTS.md`,
`CONTRIBUTING.md` and `docs/` repeating each other is drift waiting to happen.
The four non-negotiables are the standing exception: `AGENTS.md` and
`GOVERNANCE.md` both state them in full, on purpose. Leave both.

**Keep**, against all of the above: blunt phrasing where it is a real technical
caveat. Silent clamping, cloud-only features and explicit failures must stay
unambiguous, and length is not the problem there. English throughout.

**The target is half.** Count the comment lines the branch added or changed:

```bash
git diff main...HEAD -U0 -- ':!*.md' | grep -cE '^\+\s*(//|#( |$)|/\*|\*( |/|$))'
```

The pass is not done until what stands in their place is **at most half** that
number. That is the calibration, not a quota to hit by deleting a fact: cut
under the rules above until the number falls, and where a file genuinely
cannot go further, say which file and why in the report. A branch that came in
near half already is finished at whatever it reaches — the rule catches the
usual case, which is prose two to three times longer than the fact it carries.

Where the cut is hard to find, it is almost always one of these:

- a doc comment whose second paragraph re-argues a rule `AGENTS.md`,
  `docs/modes.md` or the module header already states. Delete the paragraph and
  keep the pointer;
- a `//!` header that narrates the whole design. It owes the reader the traps
  and the pointers, not a tour;
- a `///` on a field whose type and name already say it. Under `missing_docs`,
  cut it to the shortest line that satisfies the lint;
- a sentence built as "X, because otherwise Y would Z". Keep X, drop the
  counterfactual.

Report a count: comment lines added by the branch, lines after the pass, the
ratio, and how many comments were deleted outright rather than compressed.

**4. No negative or historical framing.** Docs and comments describe the code
as it is now. Refactored, renamed or deleted code leaves no trace in them.

- Cut "no longer", "used to", "previously", "was renamed to", "this replaces
  the old X", "moved out of Y", "since the split", "the former Z".
- Cut apology and deficit framing about the code itself — "unfortunately",
  "this is a hack until", "ideally this would" — unless it states a live
  constraint a reader must work around.
- Rewrite in the present: say what the thing is and what holds now.
- **Exception:** history that is load-bearing stays. A check or a test that
  exists to stop a specific regression may name it, a migration note a user
  needs to act on stays, and `CHANGELOG` entries, commit messages and release notes are history by
  design. Leave them alone.

**5. ASD-STE100.** Every comment and every line of prose the branch touched
must follow the Simplified Technical English rules in `AGENTS.md`, "Writing".
Rewrite what breaks one:

- a passive sentence becomes active;
- a sentence over 20 words (instruction) or 25 words (description) is split, or
  the half that carries no fact is cut;
- an `-ing` form that is not a name becomes a simple tense;
- two words for one object become one word, used everywhere;
- a dropped article or a dropped "that" comes back;
- a run of more than 3 nouns is broken with a preposition;
- an idiom, a metaphor or a rhetorical question is replaced with the fact it
  stood for;
- "should" becomes "must" for an obligation and "can" for a possibility;
- a sentence with more than one condition becomes a list;
- a pointer at a protocol section is `path/to/file.md N` — the path, then the
  bare number. Do not write `§`. Carry the path every time, even where the
  sentence before it named the same file: a bare `2.2` reads as a version
  number. The one exception is a section of `docs/protocol/*.md` pointing at
  another section of that same file, which keeps `§N`.

Cut first, rewrite second: a sentence that carries no fact is deleted under
rule 3 and never rewritten into a shorter one.

The strings of Studio are the exception, as `AGENTS.md`, "Writing", says.
They can run past the word count and carry a rhythm. They still state the
positive form, name no company, and invent no verification.

**6. Device file `notes:`.** Every `notes:` the branch added or changed, on a
command, on a mode and in `verified:`. These are read by somebody deciding
whether to trust a command, so they carry evidence and nothing else:

- **what the firmware does**, in the terms the wire uses — which byte, which
  field, what the device did when it received it;
- **what was observed, and on what.** "Both were sent to the unit" is
  evidence. "Should work" is not, and neither is a range read off the vendor's
  app;
- **the pointer**: `docs/protocol/<mode>.md` N, where the frame is described;
- **a trap**: silent clamping, a field that must accompany another, a mask the
  firmware drops without saying so;
- **an open question**, as an explicit `TODO`.

In a device file's `overrides:`, check which key carries the note. A note that
repeats the family's and then adds one fact is `notes_append:`, which keeps the
shared sentence and appends the model's. `notes:` replaces, so it is right only
where the family's sentence is wrong for this model. Rewrite an override that
restates the family into the append form, carrying over the model's facts and
nothing else.

Delete from a `notes:`, do not reword: a restatement of the `frame:` above it
token by token, a restatement of the argument's own `range:`, a sentence
arguing why the SDK behaves as it does — that belongs in `docs/` and in the
Rust — and any claim nobody established. `notes:` is not the place to teach
the schema: the schema is `devices/schema.yaml`.

The `verified:` block is the one place where length is a virtue, since it
records exactly what somebody exercised and what they did not. Cut nothing
from it that names an observation; cut everything from it that does not.

## Fix

Apply the fixes. Edit prose and comments freely; do not change code behavior to
make a doc true — if a doc and the code disagree on what the code should do,
stop and ask which one is right.

After editing any device file, run `cargo run -p xtask -- compat`. Never fill a
`verified`, a capability or a measurement from inference — an unverified fact
is `?` or a `TODO`.

## Translate

Run this step after the fixes, so that the translation starts from the
corrected English. A feature or a fix edits only
`apps/studio/src/assets/locales/en.json`, so the other languages fall behind.
When a language file is not in line with `en.json`, run
`node tools/locales.mjs todo`. For 5 keys or fewer to add or change,
translate them yourself: write the patch and run
`node tools/locales.mjs apply <file>`, with the rules of
`.claude/agents/translator.md`. For more, start the `translator` agent with
the Agent tool. It works on every language, also with a path argument. Check its result before you
report it: the keys and their order match `en.json`, and each value keeps
its placeholders.

## Report

A table: file, what was wrong (drift / redundant comment / negative framing /
missing doc), and the fix. Then give the row of the translator for each language:
keys added, changed and removed. List separately anything you did not fix and
why. Do not commit or push.
