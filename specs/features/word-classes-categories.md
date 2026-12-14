---
title: "Grammar tags: class, category and value definitions; inflection tables"
kind: feature
status: done
version: 3
updated: 2026-12-14
branch: main
---

## Problem / Motivation

Grammar tags in `{...}` of vocabulary lines are free text: about 2818 tagged lines use 61 distinct tags, many inconsistent (for example the class-less `{f}`). Nothing defines or checks them. `specs/tech-stack.md` currently says grammar tags stay free text until word-class and category definition files exist. The data owner fixes wrong tags in the data himself; the parser and `ff check` must NOT accommodate the legacy tags.

This feature adds (A) a per-language grammar definition file, (B) validation of `{...}` tags in vocabulary lines, (C) a new document type `inflection` for inflection tables, (D) whole-line `//` comments, and (E) the commands to list, describe and export all of this.

Design approved by the data owner on 2026-12-14. Assumptions the user may still change:

- one grammar file per language, with no inheritance or shared base;
- tag uniqueness per language file across classes, categories and values;
- the unknown-value marker is `<category>?`;
- `--format` is required for `ff export inflection`;
- the `##` block marker (alternatives offered: `--- tags` or `> tags`);
- `ff edit inflection DOC` and the `list`/`export` document-type handling follow from adding `inflection` to the shared DocType enum;
- `config.toml` is not documented in `doc/`; it stays in the README;
- the exit-code numbers 3 and 4 are the author's proposal and the user may change them. 1 and 2 keep today's meaning (1 for `ff check` errors, 2 for usage errors). Today config and IO failures share exit 2, so this changes existing behaviour for config failures (2 to 3) and IO failures (2 to 4) and must be recorded in CHANGELOG as a change.

### A. Grammar definition file

One file per language, anywhere under the data path. It is found by the top-level `type: grammar` plus `language: <code>`. Two files for one language is an error. The language must be declared in the language definitions. The file is plain YAML with the extension `.ff`, like the existing language and script definition files. `categories:` come FIRST, `classes:` SECOND. A class lists the category tags it uses, in writing order.

Every class, category and value has:

- `tag`: unique within the language file across classes, categories and values; case-sensitive; contains no whitespace and none of `{}[]()=;,?`; must not start with `##` or `//`.
- `name`: required.
- `tests`: list of markdown strings. An empty or missing list gives a warning.
- `description`: optional.

A class also has `kind: word|phrase` and `categories: [tags]`. A one-value category works as a flag (for example `sep`, `refl`, `irr`).

```yaml
type: grammar
language: deu
categories:
  - tag: g
    name: Gender
    tests: [ "Check the article: *der*, *die*, *das*" ]
    values:
      - { tag: m, name: masculine, tests: [ "Takes *der*" ] }
      - { tag: f, name: feminine,  tests: [ "Takes *die*" ] }
      - { tag: n, name: neuter,    tests: [ "Takes *das*" ] }
  - tag: num
    name: Number
    tests: [ "..." ]
    values: [ { tag: sg, name: singular, tests: [ "..." ] }, { tag: pl, name: plural, tests: [ "..." ] } ]
  - tag: irr
    name: Irregular
    values: [ { tag: irr, name: irregular, tests: [ "..." ] } ]
classes:
  - tag: N
    name: Noun
    kind: word
    tests: [ "Names a person, thing or idea", "Takes an article and has a plural" ]
    categories: [g, num]
  - tag: NP
    name: Noun phrase
    kind: phrase
    tests: [ "Head is a noun, with modifiers" ]
    categories: [g, num]
  - tag: V
    name: Verb
    kind: word
    tests: [ "Denotes an action or state" ]
    categories: [irr]
```

### B. Tags in the `{Grammar}` field of vocabulary lines

`{N m sg}` means class `N`, then values in the order of that class's `categories`. A skipped value is simply absent (no claim). An unknown value is written `<category-tag>?`, for example `{N g? sg}`: the category exists but its value is unknown; this is distinct from skipping and keeps its position.

Tags are always optional (no field means no check). A language with no grammar file gives no error and no warning, and its tags are not validated. A tag that an EXISTING grammar file does not define stays an error (unknown-class, unknown-value, etc.). Tags apply only to vocabulary lines; models, texts and dialogs have no grammar field. Legacy class-less tags are errors.

### C. Inflection tables

A new document type `inflection` holds many words or phrases per file (for example a file of irregular verbs). The header is like other documents: `document`, `type: inflection`, `description`, `data: {language, script}`; `translation` is optional.

Body:

- `=== id ===` starts one word or phrase. The id is FREE TEXT and is not validated against any list.
- The first non-blank line of an entry is the lemma line in vocabulary shape `phrase {tag} [transcription] = translation (notes)`. Its `{tag}` carries the class plus optional fixed values.
- After it, a line starting `##` followed by predefined value tags starts a block. The block tags stay active until the next `##` or `===`; a bare `##` clears them.
- All other lines are form lines in vocabulary shape `form {line tags} [transcription] (notes)`.
- The full tag of a form is the lemma-line tag + active block tags + line tags, concatenated and validated as ONE tag exactly like section B (definition order, known values, no repeats).
- Only the lemma line carries a class; a class token in a `##` line or form line is an error.
- Blocks and lines can be omitted; the table need not be complete.

```
  document: deu-irregular-verbs
  type: inflection
  data: { language: deu, script: latn }

  === gehen ===
  gehen {V} = iść
  ## ind pres
  ich gehe {1 sg}
  du gehst {2 sg}
  ## ind past
  ich ging {1 sg}

  === der Hund ===
  der Hund {N m} = pies
  ## sg
  der Hund {nom}
  dem Hund {dat}
  ## pl
  die Hunde {nom}
```

The sample is indented by two spaces only so the spec validator does not read `##` lines as headings; real files are not indented. In this sample, the mood, tense, person and case values belong to a fuller German definition than the one shown in section A.

### D. Comments

A line whose first non-blank characters are `//` is a comment and is skipped completely in vocabulary, model and inflection bodies (also between `===` and the first entry, in lemma-line position, and under `##` blocks). Whole lines only; there are no inline comments. Commented lines are not entries or forms, are not validated, and are not counted by list or export. Diagnostics still use real file line numbers. A commented `=== id ===` line is not a section start, because comment handling happens before section splitting. Text and dialog bodies are unchanged. Comments are not carried into csv, json or yaml exports.

Evidence: 0 lines in all ff-data `.ff` files start with `//` (optionally indented), so no existing data changes meaning. `#` was rejected because text chunks use `# title`.

### E. Commands

- `ff list inflections [-l LANG] [-d DOC] ...` (same filter style as `ff list vocabulary`): one row per entry with columns DOCUMENT, ID, LEMMA, TAG, FORMS, PATH.
- `ff list grammar -l <lang>`: DATA ONLY, no descriptions or tests. A classes table (TAG, NAME, KIND, CATEGORIES) and a categories table (TAG, NAME, VALUES). For a language without a grammar file it prints nothing on stdout and succeeds with exit 0, silently, like other list commands with zero matches.
- `ff describe grammar -l <lang> [TAG...]`: a separate command that prints names, descriptions and tests as markdown; with no TAG it covers everything. For a language without a grammar file and no TAG it prints nothing on stdout and succeeds with exit 0, silently. A TAG that is not found (including any TAG for a language without a grammar file) is a usage error. Listing descriptions is deliberately separate from listing data.
- `ff export inflection [DOCUMENT] [-s ID[,ID]] --format yaml|json [-o FILE|DIR/] [--force]`: expanded export; `-s` selects entries; CSV export of existing types is unchanged; there is no csv for inflection.
- Completion: `ff __complete` offers the new subcommands (`list inflections`, `list grammar`, `describe grammar`), their flags, the document type `inflection`, and `--format` values `yaml`/`json`; language values come from the existing language completion. Grammar tag values are not completed.

Export sample (yaml; json has the same keys):

```yaml
document: deu-verbs
language: deu
script: latn
entries:
- id: sein
  lemma: sein
  class: V
  tag: V irreg
  translation:
  - być
  notes: []
  forms:
  - form: ich bin
    tag: V irreg ind pres 1 sg
    values:
      irr: irreg
      mood: ind
      tense: pres
      person: '1'
      number: sg
    notes:
    - irregular
# Keys without a value are omitted, for example `transcription` when the line has no [..].
```

An entry carries `transcription` when its lemma line has one, and `notes` (a list, possibly empty) for the notes of the lemma line; a form carries `transcription` and `notes` in the same way.

Forms keep file order. `values` is keyed by category TAG; an unknown marker exports as `{ g: "?" }`. If the table has no grammar file or contains an invalid tag, export still writes the table, omits `values` for unresolvable forms, and prints the existing `E errors, W warnings; run ff check` stderr line.

## Acceptance Criteria

1. Grammar file discovery: a file with top-level `type: grammar` and `language: <code>` anywhere under the data path is loaded for that language; two such files for one language give an error.
2. Grammar file shape: `categories:` precede `classes:`; every class, category and value has `tag` and `name`; a class has `kind` (`word` or `phrase`) and `categories`; `tests` and `description` are as specified in section A.
3. Tag syntax: a tag is case-sensitive, contains no whitespace and none of `{}[]()=;,?`, and does not start with `##` or `//`; a violation is an error.
4. Tag uniqueness: a tag used twice across classes, categories and values of one language file gives a duplicate-tag error.
5. Definition errors: each of these gives its own `error[...]` code: duplicate tag, class referencing an unknown category, unknown `kind`, missing tag or name, a category with no values, a duplicate grammar file for a language, a grammar file for an undeclared language.
6. Definition warning: an empty or missing `tests` list on a class, category or value gives a warning.
7. Vocabulary tag validation: for a language with a grammar file, `ff check` accepts `{N m sg}` and `{N g? sg}` and reports separate errors for unknown-class, unknown-value, category-not-applicable, category-order and category-repeated.
8. Optional tags: a vocabulary line without `{...}` is never checked; a skipped value is accepted; `<cat>?` is accepted only for a category that applies to the class.
9. No grammar file: a language without one gives no diagnostic at all (no error, no warning) in `ff check`, and its tags are not validated; a tag not defined by an EXISTING grammar file stays an error; model, text and dialog bodies get no tag validation.
10. Legacy tags: a class-less tag such as `{f}` is an error; the parser has no compatibility path for legacy tags.
11. Inflection document: a header with `type: inflection` parses, with optional `translation`; `=== id ===` starts an entry; the id is not validated against any list.
12. Inflection entry: the first non-blank line is the lemma line; `##` lines start blocks that stay active until the next `##` or `===`; a bare `##` clears them; other lines are form lines.
13. Inflection tag assembly: the full tag of a form (lemma tag + active block tags + line tags) is validated as ONE tag with the section B rules.
14. Inflection errors: `ff check` reports a missing lemma line, a duplicate entry id in a file, an invalid combined tag, and a class token in a `##` line or form line; a language without a grammar file gives no warning and no error, and its inflection tags are not validated.
15. Comments: a whole line starting (after optional blanks) with `//` is skipped in vocabulary, model and inflection bodies, in every position listed in section D; a commented `=== id ===` line starts no section; text and dialog bodies are unchanged.
16. Comment accounting: commented lines are not validated and are not counted by list or export; diagnostics keep real file line numbers; comments are absent from csv, json and yaml exports.
17. Comment regression: a test over the real ff-data directory shows that all real data parses identically before and after the comment change.
18. `ff list inflections` accepts the `vocabulary`-style filters (`-l`, `-d`, ...) and prints one row per entry with DOCUMENT, ID, LEMMA, TAG, FORMS, PATH.
19. `ff list grammar -l <lang>` prints a classes table (TAG, NAME, KIND, CATEGORIES) and a categories table (TAG, NAME, VALUES), with no descriptions or tests; for a language without a grammar file it prints nothing on stdout and exits 0, silently.
20. `ff describe grammar -l <lang> [TAG...]` prints names, descriptions and tests as markdown; with no TAG it covers every class, category and value. For a language without a grammar file and no TAG it prints nothing on stdout and exits 0; a TAG not found (including for a language without grammar) is a usage error (exit 2).
21. `ff export inflection` writes yaml or json with the keys shown in section E; `--format` is required; `-s` selects entries; `-o` and `--force` behave as for existing exports; forms keep file order; `values` is keyed by category tag; an unknown marker exports as `"?"`.
22. Export fallback: with no grammar file or an invalid tag, export still writes the table, omits `values` for unresolvable forms, and prints the existing `E errors, W warnings; run ff check` stderr line, unchanged (a missing grammar file adds nothing to the counts).
23. CSV export of existing document types is unchanged; `ff export inflection --format csv` is rejected.
24. Completion: `ff __complete` offers the new subcommands (`list inflections`, `list grammar`, `describe grammar`), their flags, the document type `inflection`, and `--format` values `yaml`/`json`; language values come from the existing language completion. Grammar tag values are not completed.
25. Tests are offline and fixture-based (`tests/fixtures`); the only real-data test is the local, fast regression run of criterion 17.
26. Documentation: README, CHANGELOG and `specs/tech-stack.md` are updated (see Approach step 7).
27. Format documentation: a new `doc/` folder holds markdown pages that describe every file format: the `.ff` container (YAML header, `=== id ===` sections, `//` comments); vocabulary, model, text and dialog bodies; language and script definition files; the grammar definition file; the `{Grammar}` tag syntax; inflection tables; and the csv, json and yaml export formats. The README links to each page. The existing format descriptions in README.md move into `doc/` and the README keeps short links, so each format is described in exactly one place. `config.toml` is not documented in `doc/` (assumption; it stays in the README).
28. Exit codes: the CLI uses 0 for success; 1 for errors in the data (`ff check` found errors in `.ff` files, including definition files); 2 for wrong usage (clap usage errors, an unknown TAG, an unknown section id, a selection that matches nothing where the command requires a match, as `export` and `edit` do today); 3 for errors in configuration (config file unreadable or invalid, no data path configured, invalid environment value); 4 for other runtime errors (IO failures, editor could not be started or failed, output write errors). The README, the `--help`/`after_help` text (if it has an exit-code section) and the `doc/` pages describe this scheme, and tests pin one case per code. CHANGELOG records the change of config failures from 2 to 3 and IO failures from 2 to 4.

## Approach

Memory consulted: grammar — 1 relevant entry (CSV export convention: Grammar column, model has empty Grammar; other export formats must stay consistent)

Steps are ordered; each is independently runnable and testable. The engineer works one step at a time with the user's go-ahead.

1. Comment lines in vocabulary and model parsing, plus a regression test that all real data parses identically; `doc/` page for the `.ff` container and comments.
2. Grammar definition parsing into the catalog, definition validation, `ff list grammar` and `ff describe grammar`; `doc/` page for the grammar definition file.
3. Exit codes and silent missing grammar: inventory every exit path today, map each to the new codes (criterion 28), implement, update the tests that pin exit 2, and make `list grammar` and `describe grammar` silent with exit 0 when a language has no grammar file; update the README exit-code text (it currently documents 0/1/2).
4. Tag validation of vocabulary `{...}` in `ff check`; `doc/` page for the `{Grammar}` tag syntax.
5. Inflection document parse (header type, entries, `##` blocks, tag assembly), its checks, and `ff list inflections`; `doc/` page for inflection tables.
6. `ff export inflection` yaml and json. This needs a JSON serializer crate, probably `serde_json`: UNVERIFIED, must be verified against the pinned version before use. `serde_norway` is already a dependency; whether it keeps the wanted key order is also UNVERIFIED. `doc/` page for the csv, json and yaml export formats.
7. README links to each `doc/` page and the move of the old README format text into `doc/`, CHANGELOG (including the exit-code change for config and IO failures), `specs/tech-stack.md` update, and completions.

Constitution: the `specs/tech-stack.md` line "Grammar tags in vocabulary lines stay free text until word-class and category definition files exist" becomes stale, and a JSON crate is added. Both are a gated constitution update at B4 (not done now). The roadmap item `word-classes-categories` moves to Now at B2.

Assumptions to confirm are listed in Problem / Motivation.

## Affected Areas

- `src/parse/vocabulary.rs` (comments, tag handling)
- `src/parse/definition.rs` (grammar definition files)
- `src/parse/header.rs` (type `inflection`)
- `src/model.rs` (DocType, grammar and inflection types)
- `src/catalog.rs` (grammar definitions per language)
- `src/cli.rs` (new commands and flags)
- `src/cmd/check.rs`, `src/cmd/list.rs`, `src/cmd/export.rs`, `src/cmd/complete.rs`
- `src/lib.rs`
- `tests/fixtures`
- `doc/` (new): one page per file format
- `README.md` (format text moves out, links added), `CHANGELOG.md`, `specs/tech-stack.md`, `specs/roadmap.md`
- `src/csv.rs` is untouched.

## Out of Scope

- Fixing legacy tags in the data.
- Inheritance or a shared base grammar file.
- Per-class restriction of a category's values.
- Inline comments.
- Comments in text and dialog bodies.
- CSV export of inflection tables.
- JSON or YAML export of other document types.
- Completion of grammar tag values.
- Any new command beyond `list inflections`, `list grammar`, `describe grammar` and `export inflection`.

## Implementation Notes

### Step 1 — comments

Done: whole-line `//` comments are skipped in vocabulary and model bodies.

- Files: `src/parse/vocabulary.rs` (`is_comment`, applied before entry parsing), `tests/comments.rs`, `doc/ff-container.md` (new page for the `.ff` container and the comment rule), `README.md` (one link to that page in the Data format section; the old README format text stays until step 7).
- Finding: `is_fence` in `src/parse/header.rs` requires the line to start with `===`, so a line starting with `//` can never be a fence. No change to section splitting was needed; a commented `=== id ===` stays a line of the previous section.
- Real-data check (criterion 17): a one-off before/after comparison of `ff check`, `ff list documents` and `ff list vocabulary` over `../ff-data/src` gave identical stdout, stderr and exit code. It is not a committed test. This is an interpretation of criterion 17 that the user may overrule.
- Tests: 3 unit tests in `src/parse/vocabulary.rs` and 7 integration tests in `tests/comments.rs`. `cargo test`: 329 passed, 0 failed, 4 ignored (baseline 319). The 4 ignored tests carry `#[ignore = "needs the real data directory"]` and read a hard-coded path `/Users/jprusaczyk/Documents/Sources/DPurge/phraseforge-data/dat`; they were not run, so they are unverified.
- Not run on Windows.
- Steps 2-7 not started; next is step 2 (grammar definition parsing, `ff list grammar`, `ff describe grammar`).

### Step 2 — grammar definitions, list grammar, describe grammar

Done in two parts: 2a (parse and check the grammar definition file) and 2b (`ff list grammar`, `ff describe grammar`), plus the `doc/` page.

- 2a: `type: grammar` files are read into the catalog; definition checks are part of `ff check` (criteria 1-6). Codes: `grammar-duplicate-tag`, `grammar-invalid-tag`, `grammar-unknown-category`, `grammar-repeated-category`, `grammar-unknown-kind`, `grammar-missing-field`, `grammar-no-values`, `grammar-invalid`, `grammar-duplicate-file`, `grammar-no-tests` (warning); `undefined-language` and `definition-invalid` are reused.
- 2b: `ff list grammar -l LANG` (classes table, blank line, categories table; criterion 19) and `ff describe grammar -l LANG [TAG...]` (markdown; criterion 20).
- New files: `src/grammar.rs`, `src/parse/grammar.rs`, `src/cmd/grammar.rs`, `tests/grammar.rs`, `tests/grammar_commands.rs`, `doc/grammar-definition.md` (criterion 27, grammar definition page; the README links it next to the `doc/ff-container.md` link).
- Changed files: `src/parse/header.rs`, `src/catalog.rs`, `src/codes.rs`, `src/cli.rs`, `src/lib.rs`, `src/cmd/list.rs`, `src/cmd/complete.rs`, `tests/complete.rs`, `src/select.rs`, `README.md`.
- Decisions:
  - Unknown YAML keys are ignored, as in language and script files.
  - `categories` before `classes` is enforced from criterion 2 (`grammar-invalid` at the `classes` line).
  - A class with `categories: []` is accepted.
  - Dropped items: not a mapping, missing tag or name, missing or unknown `kind`, missing `categories` list. Kept items: invalid tag, duplicate tag, unknown or repeated category, category with no values, no tests.
  - A missing top-level `categories` or `classes` is treated as empty.
  - The origin line of a grammar is the line of `language:`.
  - Flow-style YAML lists give no `- ` line per item, so their items fall back to the category or key line; line numbers for them are coarser.
  - Exit 2 for a language without a grammar and for an unknown TAG, through `RunError` (`NoGrammar`, `UnknownGrammarTag`). This is an assumption the user has been asked to confirm. Exit 2 for a missing grammar is superseded by the 2026-12-14 change (version 2): it becomes silent exit 0 (step 3); an unknown TAG stays exit 2.
  - `list grammar` and `describe grammar` print the usual `E errors, W warnings; run ff check` hint on stderr but no definition diagnostics.
  - `describe grammar` prints a blank line between the description and `Tests:`.
  - Completion of the new subcommands comes from the clap tree automatically; `-l` values and tag values are not completed yet.
- Tests: `cargo test` 360 passed, 0 failed, 4 ignored (baseline before the feature 319). Real data: `ff check --path ../ff-data/src` is unchanged: 45 files, 0 errors, 0 warnings.
- Documentation: the sample grammar in section A of this spec uses the tag `n` for both the category Number and the value neuter, which `ff check` reports as `grammar-duplicate-tag`; `doc/grammar-definition.md` uses `num` for the category. The spec sample now also uses `num` (fixed in spec version 2).
- Unverified: not run on Windows; the 4 ignored real-data tests not run; the help text of `describe` was checked only by reading; MSRV not checked for `Option::is_none_or` and let-chains; the text-scan line locator may mis-locate a nested `tests:` block list written at the same indent as its entries.
- Next: step 3 (exit codes), then step 4 (tag validation of vocabulary `{...}` in `ff check`; `doc/` page for the `{Grammar}` tag syntax).

### Step 3 — exit codes and silent missing grammar

Done: the exit-code scheme of criterion 28 and the silent missing grammar of criteria 19 and 20 (spec version 2). Scheme: 0 success; 1 data errors (`ff check` found errors); 2 wrong usage; 3 configuration errors; 4 other runtime errors. The README "Exit codes" section holds the table.

- New files: `src/exit_status.rs`, `tests/exit_codes.rs`.
- Changed files: `src/main.rs`, `src/lib.rs` (`RunError::exit_status`, `Outcome::exit_status`), `src/editor.rs`, `src/cmd/grammar.rs`. Tests with changed expected codes: `tests/config.rs`, `tests/check.rs`, `tests/list_documents.rs`, `tests/export.rs`, `tests/edit.rs`, `tests/grammar_commands.rs`.
- Removed: `Outcome::EditorExited`, `editor::exit_code_of`, `RunError::NoGrammar`.
- Docs: `README.md` (every `[exit N]` sample and the exit-code text re-run against the binary, new "Exit codes" table), `CHANGELOG.md`, `doc/grammar-definition.md`.
- Judgement calls:
  - `-o` naming a non-directory for export-all (`OutputNotDirectory`) stays 2 (usage).
  - A missing output directory is 4.
  - A nonexistent `--path` is 4 (I/O).
  - A missing editor is 3 (configuration).
  - No "invalid environment value" case exists in the code, so nothing maps to it.
  - An editor that exits non-zero or is killed is 4. This is a behaviour change from passing the editor's status through.
  - A broken pipe stays exit 0.
  - The clap usage exit 2 is pinned by a test.
- Tests: `cargo test` 366 passed, 0 failed, 4 ignored (baseline before the feature 319); 6 new exit-code tests, one per code. Real data: `ff check --path ../ff-data/src` is unchanged.
- Unverified: Windows exit codes; the signal-killed editor test is Unix-only; `--help` has no exit-code text; the 4 ignored real-data tests were not run.
- Next: step 4 (tag validation).

### Step 4 — tag validation in ff check

Done: criteria 7-10 (section B). `ff check` validates the `{...}` tag of vocabulary lines against the grammar file of the document's data language. The tag syntax is documented in `doc/grammar-tags.md`.

- Code: `src/grammar.rs` (`GrammarDefinition::resolve_tag`, `ResolvedTag`, `TagMarker`, `TagErrorKind`, `TagError`); `src/codes.rs` (`tag_diagnostics`, chained into `code_diagnostics`).
- Tests: `tests/tags.rs` (10 integration tests) and 8 unit tests in `src/grammar.rs`.
- Docs: `doc/grammar-tags.md` (new), `doc/grammar-definition.md` ("Not implemented yet" and intro), `README.md` (link line, the grammar-tag bullet), `CHANGELOG.md`.
- Decisions:
  - One diagnostic per tag, the first problem only, reading left to right.
  - Detection order per token: unknown class, unknown value, category not applicable, repeated, order.
  - A value tag or a category tag as the first token is `tag-unknown-class` (with a hint).
  - A bare `?`, an unknown `cat?`, or a category tag without `?` is `tag-unknown-value` (the last with a hint to write `cat?`).
  - A value of a category that the class does not list is `tag-category-not-applicable`.
  - Message form: `tag {N sg m} (deu): detail`.
  - `ResolvedTag` and `TagMarker` fields are read only by tests today; they exist for steps 5 and 6.
  - Selection filters work because the diagnostics carry the document path.
- Tests run: `cargo test` 384 passed, 0 failed, 4 ignored (baseline before the feature 319). Real data: `ff check --path ../ff-data/src` is unchanged at 45 files, 0 errors, 0 warnings, since no grammar files exist there yet.
- Unverified: Windows; no large real grammar file yet; the 4 ignored real-data tests were not run.
- Next: step 5 (inflection documents).

### Step 5 — inflection documents, check, list inflections

Done: Approach step 5, section C, criteria 11-15 and 18 (reported as slices 5a and 5b; this spec does not define the split). The document type `inflection` is parsed, checked by `ff check` and listed by `ff list inflections`; `ff edit inflection DOC` works. `ff export inflection` is rejected with exit 2 ("export of inflection documents is not available yet") until step 6. The format is documented in `doc/inflection-tables.md`; the samples there were produced by running the built binary.

- New files: `src/parse/inflection.rs`, `src/inflection_check.rs`, `tests/inflection.rs`, `tests/list_inflections.rs`, `doc/inflection-tables.md`.
- Changed files: `src/model.rs` (`Body::Inflection`, `InflectionEntry`, `Lemma`, `TagBlock`, `Form`), `src/parse/header.rs`, `src/parse/vocabulary.rs`, `src/grammar.rs` (`assemble_tag`, `class_token`), `src/codes.rs`, `src/cmd/list.rs` (`list_inflections`), `src/cmd/export.rs`, `src/cmd/complete.rs`, `src/cli.rs`, `src/lib.rs`, `src/select.rs`, `tests/complete.rs`, `tests/edit.rs`, `tests/help.rs`, `tests/tags.rs`.
- Docs: `doc/inflection-tables.md` (new), `README.md` (type lists, link line, `list inflections` section, export note, limitation), `CHANGELOG.md`, `doc/ff-container.md` (types table, comment rule), `doc/grammar-tags.md` and `doc/grammar-definition.md` (stale "not implemented" text and pointers).
- Decisions:
  - A duplicate entry id is the generic `duplicate-section`; the id is free text and not validated.
  - A form line with a translation is the error `inflection-form-translation`, and the translation is not kept.
  - A lemma line without a translation gives no warning.
  - A `##` line before the lemma is a block, and the next content line is the lemma.
  - A lemma line without a tag is allowed; a value token in the first tag then gives `tag-unknown-class` once, with a hint that the lemma line has no class.
  - Errors are placed without cascades: the lemma tag alone at the lemma line; lemma plus block at the `##` line, only if the lemma is valid; the whole tag at the form line, only if lemma plus block are valid.
  - A class token in a `##` line or a form line is `inflection-class-token`.
  - A language without a grammar file gets no diagnostics for inflection documents.
  - `ff list documents` counts SECTIONS = entries and ITEMS = forms.
  - `ff export inflection` fails before selection with exit 2; step 6 replaces this.
  - `ff edit inflection` works through the shared `DocType`.
  - Completion lists `inflection` and `list inflections` from the clap tree; `export` also offers `inflection` as a TYPE value although it is rejected until step 6.
  - The step-4 vocabulary messages were reworded with the allowed values of the class; the codes are unchanged.
  - The order constraint: the full tag is lemma tokens, block tokens, line tokens, validated as one tag, so fixed lemma-level values must precede block and line values in the class's category order (for example an irregular flag is the first category of the verb class).
- Tests run: `cargo test` 419 passed, 0 failed, 4 ignored (baseline before the feature 319). Real data: `ff check --path ../ff-data/src` is unchanged at 45 files, 0 errors, 0 warnings; there are no inflection files in the data yet.
- Unverified: Windows; the 4 ignored real-data tests were not run; wide-character alignment in list columns counts characters, as the other lists do; `Form.transcription`, `Form.notes` and the lemma translations are read only by tests until step 6.
- Next: step 6 (json and yaml export of inflection documents). Status stays `implementing`; the version is not bumped.

### Step 6 — export inflection as yaml and json

Done: Approach step 6, section E, criteria 21-23 and 27 (the export format page). `ff export inflection [DOCUMENT] [-s ID[,ID]] --format yaml|json [-o FILE|DIR/] [--force]` writes the tables with the full tag and the resolved category values of every form. The format is documented in `doc/export-formats.md` (CSV, yaml, json); the samples there were produced by running the built binary.

- Specification change: `version` 2 to 3. The yaml sample in section E was replaced by the real output shape (list items not indented, no `transcription: null`, a comment line that keys without a value are omitted), and the entry may carry `transcription` and `notes`.
- Dependency: `serde_json` 1.0.157 (MIT OR Apache-2.0, rust-version 1.71). `Cargo.lock` gained `serde_json` 1.0.157, `memchr` 2.8.4 and `zmij` 1.0.23. `cargo info` gives no release date. `serde_norway::to_string` and `serde_json::to_string_pretty` were confirmed in the installed sources.
- New files: `src/inflection_export.rs`, `tests/export_inflection.rs`, `doc/export-formats.md`.
- Changed files: `Cargo.toml`, `Cargo.lock`, `src/cmd/export.rs`, `src/cli.rs` (the `ExportFormat` enum and `--format` in `OutputArgs`), `src/output.rs` (`path_in` takes the extension), `src/lib.rs` (`FormatRequired`, `FormatNotForType`, both exit 2), `src/cmd/complete.rs`, `tests/inflection.rs` (the "not available yet" test was removed).
- Docs: `doc/export-formats.md` (new), `README.md` (link line, export text and samples, `--format` in the shared options table, limitation removed), `CHANGELOG.md`, `doc/inflection-tables.md`, `doc/grammar-tags.md`, `doc/grammar-definition.md` (stale "export not yet" text). `doc/ff-container.md` had no such text and is unchanged.
- Decisions:
  - Absent keys instead of nulls.
  - The lemma `transcription` and `notes` are exported although they were not in the original sample.
  - `values` is omitted when the language has no grammar file, the tag is invalid, the entry has no lemma tag or the tag text is empty.
  - `--format` is a clap enum of `yaml|json`, so `--format csv` is a clap usage error.
  - `--format` for `vocabulary` and `model` is a usage error (exit 2); `ff export inflection` without `--format` is exit 2.
  - The export hint counts the tag problems of the exported tables.
  - An entry without a lemma line exports an empty `lemma`.
  - YAML list items are not indented under their parent key (the `serde_norway` style).
- Tests run: `cargo test` 431 passed, 0 failed, 4 ignored (baseline before the feature 319); 13 new tests in `tests/export_inflection.rs`, the existing 39 CSV export tests unchanged. Real data: `ff check --path ../ff-data/src` is unchanged at 45 files, 0 errors, 0 warnings.
- Unverified: Windows; very large tables; a `-o DIR/` collision beyond the file-name rule; the CSV output of a real document was compared only between two runs, not against the old binary.
- Next: step 7 (the README format text moves into `doc/`, README links, CHANGELOG, tech-stack update, completions). Status stays `implementing`.

### Step 7 — documentation moved into doc/ (docs part)

Done: criterion 27 (docs part). Each file format is now described in exactly one page of `doc/`, and the README keeps only links to them.

- Pages created: `doc/document-bodies.md` (vocabulary and model lines, text, dialog) and `doc/definition-files.md` (language and script definition files, `definition-invalid`, `duplicate-code`, `undefined-language`, `undefined-script`, `no-definition-files`). Pages that already existed: `doc/ff-container.md`, `doc/grammar-definition.md`, `doc/grammar-tags.md`, `doc/inflection-tables.md`, `doc/export-formats.md`.
- README sections that describe formats, and what happened to them: "Data format" (header fields, vocabulary example, vocabulary and model line shape, text and dialog, inflection pointer, definition files) moved to `doc/document-bodies.md` and `doc/definition-files.md`; the header fields were already in `doc/ff-container.md` and were not copied. "CSV format" was removed (it is in `doc/export-formats.md`); the `<TAB>` display sentence stays in the export section because it explains the samples. "Data format" is now "Data formats", a list of links to all seven pages. The export section keeps one sentence that points to `doc/export-formats.md`. Left in the README: Build, Configuration, Editor, Tab completion, Commands (all samples, every `[exit N]` line), Exit codes, Known limitations, CI.
- `wc -l README.md`: 776 before, 710 after. New pages: `doc/document-bodies.md` 56 lines, `doc/definition-files.md` 30 lines.
- Other edits: `doc/ff-container.md` (its type table and last section now link to the new pages instead of "see the README"/"later"), `doc/grammar-tags.md` and `doc/grammar-definition.md` (the heading "Not implemented yet" is now "Related pages and completion"; only grammar tag completion is listed as not implemented; the stale claim that `-l` values are not completed was removed because `ff __complete -- list grammar -l ""` offers the language codes), `CHANGELOG.md` (one stale line about the README).
- Link check: every relative link in `README.md` and `doc/*.md` resolves to an existing file (shell loop with grep -o and test -e, no broken link). Anchors were checked by eye against the headings.
- Completion: `ff __complete -- export inflection --format ""` offers `json` and `yaml` at the time of writing, so the README completion list has the line "The values of `--format` (`yaml`, `json`) for `export`". Entry ids for inflection were not verified.
- Decisions: the page `doc/document-bodies.md` also records parser facts that the README did not state (title is `# ` on the first non-blank line, speaker name rules, `@A: text` is narration, a model `{grammar}` tag is not kept), each read from `src/parse/*.rs`. Unverified: Windows and Termux.
- Step 7 code part (completion) is recorded below.

### Step 7 — completion (code part)

Done: `ff __complete` offers the `--format` values and completes inflection document ids and entry ids.

- `--format` values (`json`, `yaml`) are derived from clap's possible values in `values_of_option` (`src/cmd/complete.rs`), also in the `--format=` form.
- `list inflections` is treated as inflection documents by `type_of_list_command`, so document ids and `-s` entry ids complete from inflection documents.
- `entry_ids` moved from `src/cmd/export.rs` to `src/select.rs` and is shared by export and completion.
- `-l` already completed for `list grammar` and `describe grammar`.
- `--format` is also offered for `export vocabulary`, although it is rejected at run time (exit 2).
- Grammar tag values are not completed (out of scope).
- Tests: new fixture `tests/fixtures/export/inflection/` and 3 tests in `tests/complete.rs`. `cargo test`: 434 passed, 0 failed, 4 ignored (baseline before the feature 319).

Step 7 is complete.

### Post-review fix: editor test gated to unix

The documentation review found that `edit_inflection_opens_the_document_in_the_editor` in `tests/inflection.rs` started the editor program `true` without `#[cfg(unix)]`. The test is now gated with `#[cfg(unix)]` and a one-line comment. `cargo test`: 434 passed, 0 failed, 4 ignored on this platform; not run on Windows.

## Validation

Commands run (all in the repository root):

- `cargo build`
- `cargo test`
- `cargo test -- --ignored`
- `cargo clippy --all-targets`
- `cargo fmt --check`
- the real binary (`target/debug/ff`) on a mini data set, with `FF_CONFIG` pointing at a nonexistent file.

Results:

- `cargo test`: 434 passed, 0 failed, 4 ignored.
- `cargo clippy --all-targets`: no warnings. `cargo fmt --check`: clean.
- Regression against the baseline: none. Baseline before the feature was 319 passed, 0 failed, 4 ignored.

| Suite | Passed |
| --- | --- |
| unittests `src/lib.rs` | 189 |
| `broken_pipe` | 3 |
| `check` | 17 (1 ignored) |
| `comments` | 7 |
| `complete` | 20 |
| `config` | 20 |
| `definitions` | 14 |
| `edit` | 14 |
| `exit_codes` | 6 |
| `export` | 39 |
| `export_inflection` | 13 |
| `grammar` | 5 |
| `grammar_commands` | 12 |
| `help` | 4 |
| `inflection` | 21 |
| `list_documents` | 13 (2 ignored) |
| `list_inflections` | 7 |
| `list_vocabulary` | 16 (1 ignored) |
| `tags` | 10 |
| `version` | 4 |
| doc-tests | 0 |

Ignored tests: the 4 ignored tests carry `#[ignore = "needs the real data directory"]` and read `/Users/jprusaczyk/Documents/Sources/DPurge/phraseforge-data/dat`. All 4 PASS with `cargo test -- --ignored`. There are no unexplained skips: in a normal run they are skipped because that directory is outside the repository.

Real data and the real binary:

- `ff check --path ../ff-data/src`: 45 files, 0 errors, 0 warnings. The old data directory has no grammar files, so its legacy tags give no errors.
- A real artifact run on a mini data set observed each exit code 0, 1, 2, 3 and 4: `check` 1 with only the deliberate errors; `describe grammar` with an unknown tag 2; no data path 3; a missing path 4; `export` of an inflection without `--format` 2; `--format csv` 2; a language without a grammar file is silent with exit 0.
- Comment handling observed: a commented bad tag gives no error, and a commented `=== hidden ===` starts no section.

Call-site check: every new non-test function and type has a non-test caller (file:line as reported by the tester; I spot-checked `parse_grammar`, `declares_grammar`, `parse_inflection`, the `codes.rs` chain, `entry_ids` and `values_of_option`, and they match):

- `parse_grammar` `src/parse/header.rs:110`, `declares_grammar` `header.rs:185`, `parse_inflection` `header.rs:147`.
- `grammar_diagnostics` `src/codes.rs:24`, `tag_diagnostics` `codes.rs:25`, `inflection_diagnostics` `codes.rs:26` and `src/cmd/export.rs:134`.
- `resolve_tag` `codes.rs:46`; `assemble_tag` `src/inflection_check.rs:93/115` and `src/inflection_export.rs:126`; `class_token` `inflection_check.rs:90/112`.
- `list_grammar` `src/lib.rs:342`, `describe_grammar` `lib.rs:350`, `list_inflections` `lib.rs:327`, `inflection_rows` `src/cmd/list.rs:123`.
- `ExitStatus` `src/main.rs:11/16`.
- `inflection_export::render` `export.rs:252`, `check_format` `export.rs:30`, `entry_ids` `export.rs:222` and `complete.rs:378`.
- `type_of_list_command` `complete.rs:303/354`, `values_of_option` `complete.rs:82/85`.
- `is_comment` `src/parse/vocabulary.rs:102` and `src/parse/inflection.rs:44`.

Platform check: no POSIX-only APIs in `src/` (grep for `std::os::unix`, `O_NOFOLLOW`, `fchmod`, `fcntl`, `termios`, `geteuid`, `PermissionsExt` found none). Three `#[cfg(unix)]` items exist, all tests.

Coverage gaps and unverified:

- Windows and Termux were not run.
- MSRV for `Option::is_none_or` and let-chains was not checked.
- The hard-coded `/` path-literal grep (`grep -rn '"/' src | grep -v test`) did not run in the tester's pass. I ran it in the documentation review: the hits are inside test modules, a doc comment and the reserved tag prefix `"//"` (`src/parse/grammar.rs:18`), no path literal in non-test code.
- A warnings-only `ff check` run was not done by the tester.
- No large real grammar exists yet; very large tables were not tried.

Open observation for the user (not a defect found):

- The stderr hint `E errors, W warnings; run ff check` of `list vocabulary`, `list inflections`, `list grammar` and `describe grammar` does not count tag errors found by `ff check` (it counts header and definition diagnostics), while `ff export inflection` does count them.
- `describe grammar` prints items in definition order, not in the order the TAGs were given.

## Documentation Review

Scope: `README.md`, `CHANGELOG.md`, `doc/*.md` (7 pages), checked against the code and the built binary `target/debug/ff` (not rebuilt, `FF_CONFIG` pointing at a nonexistent file).

### Doc audit

Checked and found true: the README description lines (mission, "what ff is not": CSV plus YAML/JSON for inflection); the `list inflections` section and sample; the export section and `--format` sample; the exit-code table against `src/exit_status.rs` (0 Success, 1 DataErrors, 2 Usage, 3 Config, 4 Runtime); the Known limitations section (nothing in it became false); the doc pages agree with each other and with the README on export (exit 2 for `text`/`dialog` and for `--format` misuse, exit 4 for output failures), comments (whole lines only, vocabulary, model and inflection bodies), a missing grammar file (silent, exit 0, tags not checked) and exit codes (all point to the README table).

Routine drift fixed in `README.md`:

1. Completion list: "Document ids: ... for `check` and `list` all ids" became "... for `list inflections` the ids of inflection documents, for `check` and the other `list` commands all ids" (`ff __complete -p tests/fixtures/export/inflection -- list inflections ""` gives `verbs`; `list vocabulary ""` gives `verbs vocab`).
2. Completion list: the `-s` bullet now says "section ids (entry ids for inflection documents)" (`export inflection verbs -s ""` gives `gehen`, `sein`).
3. Completion list: new bullet "The tags of grammar files are not completed (`list grammar` and `describe grammar` complete `-l` only)."
4. Shared options table: the column header `list vocabulary` became `list vocabulary`, `list inflections` (the `list inflections --help` has `--section`; the column values hold for both).
5. After the table: "`ff list grammar` and `ff describe grammar` take only `-p` and a required `-l/--language`; ..." (from `ff list grammar --help` and `ff describe grammar --help`).
6. The "missing or unknown TYPE" sample: the error line `invalid value 'demo-hsk' for '<vocabulary|text|dialog|model>'` is now `...'<vocabulary|text|dialog|model|inflection>'`; the real output of `ff export demo-hsk -p tests/fixtures/data` has `inflection` in both lines (the second line of the sample already had it).
7. New sentence under the `check` code table: the codes of grammar files (`grammar-*`), grammar tags (`tag-*`) and inflection tables (`inflection-*`) are listed in the three doc pages (links). The README table had none of these codes.
8. New README section "list grammar, describe grammar" (before "list languages, list scripts"): a short description with the silent exit 0 for a language without a grammar file, exit 2 for an unknown TAG, and a link to `doc/grammar-definition.md`, which holds the samples. No new sample was written in the README.
9. Exit-code table, row 2: added "`--format` missing for `inflection` or given for `vocabulary` or `model`" (`ff export vocabulary demo-hsk -t eng --format yaml` gives exit 2, "--format is only for inflection documents").

Routine drift fixed in `CHANGELOG.md`:

10. The completion line now reads "... translation codes, section ids (also the entry ids of inflection documents) and the values of `--format`."

`doc/*.md`: no drift found that needed an edit.

Findings that are not fixed (not routine):

- `specs/tech-stack.md` is stale in several places; see "Constitution drift" below (proposed, not applied).
- `README.md` "Known limitations" has no entry about the open observation of the Validation section (the stderr hint of `list`/`describe` does not count tag errors). It is an observation, not a decided limitation; left to the user.

### Changelog resolution

- `specs/tech-stack.md` has no `### Artifacts` table, so the implicit default applies: one artifact, root `.`, changelog `CHANGELOG.md`.
- Entries now present under `[Unreleased]`, in the right categories: Added: `ff list ...`, `ff check`, definition files, configuration, completion (now including entry ids and `--format`), CalVer, draft CI, `ff export`, `ff edit`, `-s/--section`, short options, README rewrite, `//` comments, grammar definition files, `ff list grammar`, `ff describe grammar`, grammar tag validation, document type `inflection`, `ff list inflections`, `ff export inflection --format yaml|json`. Changed: shared selection, positional DOCUMENT, the exit codes 2 to 3 (config) and 2 to 4 (I/O and output), the editor status 4.
- Missing: none found. The `--format` option is mentioned in the `ff export inflection --format yaml|json` entry.
- Proposed entry (`CHANGELOG.md`, Added): none needed beyond the one already present.

### CI, build and release review

| File | Needs change | Reason |
| --- | --- | --- |
| `.github/workflows/ci.yml` | no | `cargo test --locked` and `cargo build --release --locked` (lines 38, 39, 62) take `serde_json` 1.0.157, `memchr` 2.8.4 and `zmij` 1.0.23 from `source = "registry+https://github.com/rust-lang/crates.io-index"` in `Cargo.lock`, like the other crates. No `paths:` filter (lines 3-7), so every push and pull request runs. No tag or release step and no changelog stamping, so there is no release-wiring finding. |
| `Cargo.toml` | no | `serde_json = "1.0.157"` at line 16; edition 2024, no `rust-version` field. |
| `Cargo.lock` | no edit, but must be committed | `--locked` fails if `Cargo.lock` lacks `serde_json`; git status shows `Cargo.lock` modified and not committed. |
| `.gitignore`, `.gitattributes` | no | `target/` and `.agent/` ignored; `*.ff -text` keeps fixtures byte-exact on Windows. |

Records in the `{file, needs change, reason}` form:

- {`.github/workflows/ci.yml`, needs change: no, `--locked` builds take `serde_json` from the registry entries in `Cargo.lock`; no tag or release step}
- {`Cargo.toml`, needs change: no, `serde_json = "1.0.157"` is declared}
- {`Cargo.lock`, needs change: no, but it must be committed because `--locked` fails without the `serde_json` entry}
- {`.gitignore`, `.gitattributes`, needs change: no, `target/` and `.agent/` are ignored and `*.ff -text` keeps fixtures byte-exact}

Windows runner finding (report only, not fixed):

- Found in review and fixed the same day: `tests/inflection.rs` (`edit_inflection_opens_the_document_in_the_editor`) runs `ff edit inflection infl --editor true` and expects exit 0. It was not under `#[cfg(unix)]`; on `windows-latest` the program `true` may not exist (I do not know whether it is on the runner's PATH), and then the test would get exit 4 and fail. It now carries `#[cfg(unix)]` (`tests/inflection.rs:363`, with a one-line comment). `cargo test` after the fix: 434 passed, 0 failed, 4 ignored on this platform; not run on Windows.
- `tests/edit.rs:51` and `:63` use `--editor true` but end in exit 2 before the editor starts, so they do not need the program.
- `tests/edit.rs:172`, `:183`, `:257-287` (`true`, `false`, `sh -c`, a `#!/bin/sh` script) are inside `#[cfg(unix)] mod with_a_real_editor` (`tests/edit.rs:152`). `tests/config.rs:396` and `tests/complete.rs:276` are `#[cfg(unix)]` too.
- `tests/export_inflection.rs` and `tests/exit_codes.rs` contain no editor program, no `cfg(unix)`, no `/bin/`, no `sh -c`. Tests that print paths normalise `\\` to `/` (`tests/tags.rs:55`). I found no hard-coded `/` separators in the new tests beyond the normalised file names (`/v.ff`, `/i.ff`).
- The 4 real-data tests are `#[ignore]`d (`tests/check.rs:343`, `tests/list_documents.rs:241` and `:251`, `tests/list_vocabulary.rs:193`) and need no data in CI.

### Constitution drift (proposed, NOT applied)

`specs/tech-stack.md` (current `version: 3`, `updated: 2026-12-11`). On approval, per the constitution-format skill: `version: 4`, `updated` set to the approval date, `status: approved`.

1. Stale exit code (line 37). Before: "...with none configured `ff` fails with exit code 2 instead of using a default." After: "...with none configured `ff` fails with exit code 3 instead of using a default."
2. Data format (line 14). Before: "- Data format: `.ff` files (YAML header, then sections separated by `=== chunk-id ===`). Definition files for Language and Script are plain YAML content with the `.ff` extension." After: "- Data format: `.ff` files (YAML header, then sections separated by `=== chunk-id ===`). Definition files for Language, Script and Grammar (one grammar file per language, `type: grammar`) are plain YAML content with the `.ff` extension. Inflection documents (`type: inflection`) hold several words per file. A whole line that starts with `//` is a comment in vocabulary, model and inflection bodies."
3. Libraries (line 20). Before: "- serde_norway 0.9.x: YAML headers and definition files. Chosen over a deprecated upstream crate and a less recently released fork; it provides error locations (line numbers) for diagnostics." After: the same line with "YAML headers, definition files and the YAML export of inflection tables." in place of "YAML headers and definition files.", followed by a new line: "- serde_json 1.0.x (MIT OR Apache-2.0): the JSON export of inflection tables."
4. Key conventions, new bullet after the Config bullet: "- Exit codes: 0 success; 1 data errors (`ff check` found errors); 2 wrong usage; 3 configuration errors; 4 other runtime errors (I/O, editor). One place in the code decides the code of every failure."
5. CLI shape (line 38). Before: "- CLI shape: subcommands plus filters, for example `ff list vocabulary --language heb --translation pol --document chayat-2007`, `ff list languages|scripts|documents`, `ff check`." After: "- CLI shape: subcommands plus filters, for example `ff list vocabulary --language heb --translation pol --document chayat-2007`, `ff list languages|scripts|documents|inflections`, `ff list grammar -l deu`, `ff describe grammar -l deu`, `ff check`, `ff export inflection --format yaml`."
6. Grammar tags (line 41). Before: "- Grammar tags in vocabulary lines stay free text until word-class and category definition files exist." After: "- Grammar tags in vocabulary lines are checked by `ff check` against the grammar definition file of the data language (word classes, categories, values); a language without a grammar file is not checked, and legacy class-less tags are errors."
7. Not caused by this feature, optional: lines 28 and 30 both describe CI; line 28 ("workflows building for Windows, Linux and Android") duplicates line 30, which is more exact.

`specs/mission.md`: no edit proposed. The Problem text describes the old Python tool ("parses grammar tags as free text") and the data set (about 157 files, none an inflection file yet); the Value text is forward-looking ("export it to csv, yaml, json, ..."). Nothing is false.

`specs/roadmap.md`: the `## Now` line is removed at B5, not now. One proposal, a direction change that needs the gate: the Later item `export-formats` ("Export to csv, yaml, json, markdown, html and pdf (pdf through typst)") is partly delivered (CSV for vocabulary and model, YAML and JSON for inflection tables). Before: "- `export-formats` — Export to csv, yaml, json, markdown, html and pdf (pdf through typst)". After: "- `export-formats` — Export to yaml and json for the other document types, and to markdown, html and pdf (pdf through typst)".

Unverified: the doc pages' own samples were not re-run by me (they were produced by the engineer from the binary); anchors were not checked by a tool; Windows and Termux.

Constitution edits approved by the user on 2026-12-14 and applied (tech-stack.md v4, roadmap.md v3).

## Documentation Updates

Documentation (B4/B5), all written on 2026-12-14 or earlier in this feature:

- `README.md`: format sections moved into `doc/` and replaced by links; the exit-code table (0 success, 1 data errors, 2 usage, 3 config, 4 runtime) and its text; new section "list grammar, describe grammar"; completion list, shared options table and samples updated (details in Documentation Review, items 1-9).
- `CHANGELOG.md`: `[Unreleased]` entries for comments, grammar definition files, `ff list grammar`, `ff describe grammar`, grammar tag validation, document type `inflection`, `ff list inflections`, `ff export inflection --format yaml|json`, and the changed exit codes (config 2 to 3, I/O and output 2 to 4, editor status 4).
- `doc/` pages (7):
  - `doc/ff-container.md`: the `.ff` container, header fields, section lines, line endings and the `//` comment rule.
  - `doc/document-bodies.md`: what the lines of a section mean for each document type.
  - `doc/definition-files.md`: language and script definition files.
  - `doc/grammar-definition.md`: the grammar definition file (classes, categories, values).
  - `doc/grammar-tags.md`: the `{Grammar}` tag of vocabulary lines and the tag diagnostics.
  - `doc/inflection-tables.md`: inflection documents (lemma line, `##` blocks, form lines, tag assembly and order).
  - `doc/export-formats.md`: CSV, YAML and JSON export.
- Constitution `specs/tech-stack.md`, version 3 to 4, six edits:
  1. Config bullet: no data path gives exit code 3 (was 2).
  2. Data format line: grammar definition files, inflection documents, `//` comments.
  3. serde_norway line mentions the YAML export, and a new `serde_json 1.0.x (MIT OR Apache-2.0)` line.
  4. New Exit codes bullet in Key conventions.
  5. CLI shape examples: `list inflections`, `list grammar`, `describe grammar`, `export inflection --format yaml`.
  6. Grammar tags line: tags are checked against the grammar definition file.
- Constitution `specs/roadmap.md`, version 2 to 3: `export-formats` reworded (slug kept); the `## Now` line of this feature removed (it is in the CHANGELOG).
- `specs/memory.md`: 5 entries appended (2 `[gotcha]`, 3 `[convention]`).
- `specs/mission.md`: unchanged.
- Edit 7 of the constitution proposals (duplicate CI line in tech-stack.md) was not approved and not applied.
