---
title: Parse all .ff data; list and check commands
kind: feature
status: done
version: 1
updated: 2026-12-11
branch: main
---

## Problem / Motivation

No tool verifies the PhraseForge data or reports on it, and language and script codes are hardcoded in the old tool. This feature adds a parser for every `.ff` file plus the `list` and `check` commands.

Data facts (verified against the real data directory):

- 157 `.ff` files: 146 + 5 vocabulary, 3 text, 3 dialog. No model file exists in the current data directory, so model parsing is verified with fixtures only.
- 152 of 157 files use CRLF line endings; 0 have a BOM.
- `document` ids are NOT unique (23 files have document `frequency`). A document's identity is therefore (document, type, data language+script, translation language+script), and the path disambiguates.
- Some vocabulary lines have no ` = ` (for example `们 [-men]`).
- One real file (`heb-hebr/chayat-2007-vocabulary-eng-latn.ff`) has header translation `eng` but a Polish body. This is not detectable and not in scope.
- Dialog speakers are arbitrary names (`@Carmen:`, `@A:`) with indented lines. Text and dialog chunks start with `# title`.

Assumptions (the user can change any of these at approval):

- (a) An `FF_CONFIG` environment variable is added so tests can exercise the config layer offline. Keep. `PHRASEFORGE_PATH` is shared with other PhraseForge tools, so it carries the PhraseForge prefix; settings specific to `ff` use the `FF_` prefix.
- (b) When no path is configured at any layer, `ff` fails with the error "no data path configured (use --path, PHRASEFORGE_PATH or the config file)" rather than scanning the current directory.
- (c) `ff list texts|dialogs` is out of scope; the documents list covers them.
- (d) Translation notes `(...)` stay raw; there is no rule for splitting them yet. SUPERSEDED by step 4b: a trailing `(...)` on the translation side is split into `notes`.

## Acceptance Criteria

1. `ff list documents --path <dir>` finds every `.ff` file recursively (sorted by path) and prints one row per document with the columns DOCUMENT TYPE DATA TRANSLATION SECTIONS ITEMS PATH. On the real data directory it lists 157 rows. Model documents are listed too, with their SECTIONS and ITEMS counts. A model-specific `ff list models` is NOT added (like texts and dialogs, `list documents` covers them).
2. `ff list vocabulary` prints entries with the filters `--language`, `--script`, `--translation` and `--document`. `ff list languages` and `ff list scripts` print CODE NAME DOCUMENTS ENTRIES, taking codes and names from the definition files plus counts from the data.
3. `ff check` reports diagnostics as `path:line: error|warning[code]: message` and a summary line (`N files, E errors, W warnings`). It exits 1 on any error, 0 with only warnings, and 2 on an IO, config or CLI failure. Parsing never aborts on bad data.
4. Checks. Errors: invalid or missing header field; unknown `type`; duplicate section id within a file; unbalanced `{` or `[` in a vocabulary line; language or script code not declared in any definition file (when definitions are loaded); duplicate code across definition files. Warnings: vocabulary line without ` = ` (`vocab-no-translation`); `{grammar}` tag in a model line (`model-grammar-tag`); no definition files found, so codes were not checked. The translation separator ` = ` is the first `=` outside any `[...]` and `{...}` (user decision: the data uses `[=trả]` variant notation). Model bodies are parsed like vocabulary but without grammar; the model line shape is `phrase [transcription] = translation (notes)` with the translation required. A model line without ` = ` gives the same warning code as vocabulary (`vocab-no-translation`, message wording per type); an unbalanced `[` or `{` in a model line is an error as for vocabulary; a `{grammar}` tag in a model line gives `warning[model-grammar-tag]` (assumption: warning, not error; the user can change it).
5. CRLF is handled (trim `\r`) and a BOM is stripped. Invalid UTF-8 gives an error diagnostic, never a panic.
6. Language and Script definition files are plain YAML with the extension `.ff`, a top-level `type: language` or `type: script`, and `items: [{code, name, description?}]`, with no `===` sections. The top-level `type` decides the kind of file: vocabulary|text|dialog|model = container; language|script = definition; anything else or missing = error. Only `.ff` files are parsed (`.txt` is ignored). Grammar tags stay free text. Translations are kept as raw strings split on `;` and trimmed. A trailing `(...)` on the translation side is split into separate notes (step 4b; this supersedes the earlier "notes left inside" rule).
7. Config: `--path <DIR>` (repeatable, global) > `PHRASEFORGE_PATH` (std `split_paths`, OS separator) > `path = [...]` in the TOML config > the default from assumption (b). The first non-empty layer wins as a whole; lists are not merged. The config file is `FF_CONFIG` if set, else on Windows `%APPDATA%\ff\config.toml`, else `$XDG_CONFIG_HOME/ff/config.toml` or `$HOME/.config/ff/config.toml` (also on Termux). A missing config file is fine; an invalid one is an error naming file and line. Relative paths in the config file resolve against the config file's directory; CLI and environment relative paths resolve against the current directory. Directory symlinks are not followed.
8. Tab completion: the hidden command `ff __complete -- <word>...` receives all words typed so far (the last may be empty) and prints one candidate per line, sorted and unique: subcommands, long flags, `completions` shell names, and language, script and document values from the loaded data. It never prints errors and always exits 0. `ff completions bash|powershell` prints a script that calls it. Shell-level behaviour is verified manually. This is a deliberate deviation from the first wording (`ff __complete <kind> [prefix]` with kinds language, script, document, subcommand, flag); see Step 7.
9. `ff --version` prints the CalVer version `2026.12.0` (format YYYY.M.PATCH, taken from the `Cargo.toml` version).
10. CI: a GitHub Actions workflow runs `cargo test` on ubuntu-latest and windows-latest and cross-builds for Android (aarch64-linux-android). Actually running on Termux is a manual check.

## Approach

Memory consulted: no memory.md exists yet — none relevant

No third-party crates except clap (CLI), serde, toml and one YAML crate. `serde_yaml` is reported deprecated; the candidates are `serde_yaml_ng` and `serde_norway`, and the choice needs error line numbers. ALL crate and API claims here are UNVERIFIED and must be verified against the installed crate versions before use.

Parsing: a hand-written line parser. The header is the lines before the first `=== id ===` line, parsed with the YAML crate. Bodies are parsed line by line so each item carries its line number.

Module layout in `src/`: `main.rs` (thin), `lib.rs`, `cli.rs`, `config.rs`, `discover.rs`, `model.rs`, `diag.rs`, `parse/{header,vocabulary,text,dialog,definition}.rs`, `catalog.rs`, `cmd/{list,check,complete}.rs`.

Data structures (Rust sketches):

- `Language` / `Script` { code, name, description: Option, origin: Origin { path, line } }
- `LangScript` { language, script }
- `DocType` enum: Vocabulary | Text | Dialog | Model
- `Header` { document, doc_type, description, data: LangScript, translation: Option<LangScript> }
- `Section<T>` { id, line, items } (vocabulary and model bodies)
- `Located<T>` { value, line }
- `Body` enum: Vocabulary(Vec<Section<VocabularyEntry>>) | Model(Vec<Section<ModelEntry>>) | Text(Vec<TextSection>) | Dialog(Vec<DialogSection>)
- `Document` { path, header, body }
- `VocabularyEntry` { phrase, grammar: Option<String>, transcription: Option, translations: Vec<String>, notes: Vec<String>, line }
- `ModelEntry` { phrase, transcription: Option, translations: Vec<String> (same raw `;` split as vocabulary), notes: Vec<String>, line }
- `Text` { title: Option<Located<String>>, lines }; `TextSection` { id, line, text }
- `Turn` { speaker: Option<String>, paragraphs: Vec<Vec<Located<String>>>, line }
- `DialogItem` enum: Turn | Narration(Located<String>)
- `Dialog` { title, items }; `DialogSection` { id, line, dialog }
- `Severity` enum: Error | Warning
- `Diagnostic` { severity, path, line: Option, code, message }

Vocabulary and model share one line parser for phrase, transcription, translations and notes; a grammar tag is allowed only for vocabulary. Text and dialog use wrapper section structs instead of `Section<Text>` (implementation deviation recorded under Step 4).

Error model: each file yields `(Option<Document>, Vec<Diagnostic>)`. `list` prints only a count line on stderr (`3 errors, 5 warnings; run ff check`).

Alternatives rejected: fixed definition file names (brittle). Dynamic completion through the clap_complete `CompleteEnv` is unverified and an unstable feature; it is kept as a fallback to evaluate during step 7.

Sample output (illustrative, not verified):

```
$ ff list languages
CODE  NAME  DOCUMENTS  ENTRIES
...rows...

$ ff list documents --language ind
(two rows: soravia-2002 dialog and soravia-2002 text, each with its PATH)

$ ff list vocabulary --language cmn --translation eng --document hsk-2025
hsk-2025  1  的 [de] = of; ~'s (possessive particle)

$ ff check
dat/cmn-hans/boya-2013-vocabulary-pol-latn.ff:38: warning[vocab-no-translation]: "们 [-men]" has no " = translation"
tests/fixtures/bad/unknown-lang.ff:5: error[undefined-language]: language "xxx" is not defined in any language file
157 files, 1 error, 1 warning
```

Ordered plan (8 small steps, each runnable):

1. `ff list documents --path DIR` on real data. Files: `Cargo.toml` (version 2026.12.0), `main`, `lib`, `cli`, `discover`, `parse/header`, `model` (Header only), `cmd/list`. Tests: unit tests on header split and parse including CRLF; integration test over `tests/fixtures/data/{heb-hebr,ind-latn,cmn-hans}`; manual run on the real directory shows 157 rows.
2. Diagnostics and `ff check` header errors, exit codes. Files: `diag.rs`, `cmd/check.rs`; fixtures in `tests/fixtures/bad`.
3. Vocabulary and model bodies and `ff list vocabulary` with filters. Files: `parse/vocabulary.rs` (shared line parser, used for models too), `catalog.rs`. Table-driven unit tests: repeated phrase, `{}`, `[]`, missing ` = `, unbalanced bracket, a model line with a grammar tag, a model line without a translation. One small CRLF model fixture under `tests/fixtures/data/`.
4. Text and dialog parsing and their checks.
5. Definition files, `ff list languages|scripts`, undefined-code check (fixtures in `tests/fixtures/defs`).
6. Config layers (`config.rs`). Integration tests set environment variables only on the child process and use a scratch TOML in a temp directory; one test per precedence pair.
7. Completion (`cmd/complete.rs`).
8. CI workflow `.github/workflows/ci.yml` and `ff --version`.

Risks:

- Android CI can likely only cross-build; the first real run on the phone is manual (Medium).
- YAML crate choice (Medium).
- CRLF is the norm (152 of 157 files), so a CRLF fixture is needed from step 1.
- Invalid UTF-8 must not panic.

Testing strategy: all tests are offline and scripted under `cargo test`, taking seconds, with small fixtures under `tests/`. One `#[ignore]` (or manual) run against the real data directory currently expects `157 files, 34 errors, 1704 warnings` (13 `duplicate-section` and 21 `unbalanced-bracket` errors in known files; 1702 `vocab-no-translation` and 2 `no-definition-files` warnings, the latter because no definition files exist yet; see the Decisions bullet in Implementation Notes). The test pins the exit code, the error codes and files, not the warning count, and must be updated when the data is fixed. No screenshots, no network.

Security: a local, read-only, single-user tool; no hardening is proposed.

## Affected Areas

New project files only: `Cargo.toml`, `src/**`, `tests/**`, `.github/workflows/ci.yml`. Nothing existing changes except `specs/`.

## Out of Scope

- Exports.
- Normalize and dedupe.
- Move, merge and delete.
- Word-class and category files, and grammar-tag validation.
- Remote sources.
- `.txt` parsing.
- `ff list texts|dialogs`.
- Translating, an LLM, a database.

## Implementation Notes

### Step 1 — DONE

`ff list documents --path DIR` works. `--path` is global and repeatable. With no path, `ff` exits 2 with "no data path configured (use --path, PHRASEFORGE_PATH or the config file)".

Files:

- `Cargo.toml` (package ff-cli, version 2026.12.0, edition 2024, lib `ff_cli`, bin `ff`)
- `.gitattributes` (`*.ff -text`)
- `src/{main,lib,cli,discover,model}.rs`
- `src/parse/{mod,header}.rs`
- `src/cmd/{mod,list}.rs`
- `tests/list_documents.rs`
- Fixtures: `tests/fixtures/data/{heb-hebr (CRLF),ind-latn,cmn-hans}` and `tests/fixtures/bad/unknown-type.ff`

Crates pinned: clap 4.6.10 (derive), serde 1.0.230 (derive), serde_norway 0.9.42. serde_norway was chosen over serde_yaml_ng because it has the more recent release (2024-12-21 against 2024-05-26) and the serde_yaml 0.9 API. It has `Error::location()` for step 2; this was read in the source and is not yet called.

Deviations and notes:

- Step 1 output columns are DOCUMENT TYPE DATA TRANSLATION SECTIONS PATH. ITEMS is deliberately deferred to step 3.
- A section fence line must be at least 6 characters.
- Header failures print `path: error: ...` plus `N file(s) could not be listed` to stderr. This is a placeholder for the step 2 diagnostics.
- `ff --version` already works through clap; the plan puts it in step 8.

Verification (re-run by the coordinator):

- 9 unit tests (`parse::header`) and 5 integration tests pass.
- 1 ignored real-data test passes with `cargo test -- --ignored`. It hardcodes the absolute real-data path, so it runs only on this machine.
- On the real data directory: 157 rows, empty stderr, exit 0.
- `cargo fmt --check` and `clippy --all-targets` are clean.

Unverified:

- Windows and Termux behaviour (nothing was run there).
- A header that is not a YAML mapping (the error wording comes from the crate).
- `--path` placed before the subcommand.

### Step 2 — DONE

`ff check` reports header-level diagnostics. Diagnostics go to STDOUT as `path:line: error[code]: message`, ordered by path then line (a diagnostic with no line sorts first), followed by `N files, E errors, W warnings` (singular and plural forms are correct). Exit 1 on any error, 0 otherwise, 2 for IO, CLI or config failures.

New files: `src/diag.rs`, `src/cmd/check.rs`, `tests/check.rs`. Fixtures `tests/fixtures/bad/{missing-type,missing-data-language,invalid-yaml,duplicate-section,invalid-utf8,crlf-bad-header}.ff`, in addition to the existing `unknown-type.ff`; `crlf-bad-header.ff` has CRLF plus a BOM.

Edited files:

- `src/lib.rs`: `Outcome { Clean, ErrorsFound }`.
- `src/main.rs`: `ErrorsFound` gives exit 1.
- `src/cli.rs`: `Check` subcommand.
- `src/cmd/list.rs`: shared loader `load_file`, returning `(Option<ParsedFile>, Vec<Diagnostic>)`. `list` prints the count line `E errors, W warnings; run ff check` on stderr only when there is a diagnostic, and still exits 0.
- `src/parse/header.rs`: `parse_text`.
- `src/parse/mod.rs`.

`ParsedFile.sections` is `Vec<SectionFence { id, line }>` with `section_count()`.

Codes in this step:

- `unreadable-file`.
- `invalid-utf8`, with the line of the first bad byte.
- `header-invalid`, with the line from serde_norway `Error::location()`. A missing `type`, an empty file and a non-mapping header are all `header-invalid`.
- `unknown-type`, with no line.
- `duplicate-section`, with the line of the second occurrence.

Notes:

- Definition files (`type: language|script`) are skipped silently until step 5. This also skips duplicate-section detection for them.
- `Severity::Warning` has no producer yet; the first warnings arrive in step 3.
- The YAML crate messages already contain "at line N column M", so that text appears twice. The crate wording is kept.

Decisions:

- Duplicate section ids stay ERRORS (user decision). The real data has 13 of them in 4 files: `cmn-hans/hsk-2025-vocabulary-eng-latn.ff` (ids 3, 4, 5, 6, 7), `cmn-hans/yuedu-2009-vocabulary-pol-latn.ff` (a20), `cmn-hant/hsk-2025-vocabulary-eng-latn.ff` (ids 2, 3, 4, 5, 6, 7) and `heb-hebr/frequency-vocabulary-pol-latn.ff` (22). Ids restart per level, which makes chunk selection ambiguous. The user will fix the data. At the end of step 2 the real data yielded `157 files, 13 errors, 0 warnings` (all `duplicate-section`); the state after step 3 is recorded under Step 3.

Verification (re-run by the coordinator): 24 lib unit tests, 6 check integration tests (+1 ignored) and 5 list integration tests (+1 ignored) pass. `cargo fmt` and `clippy` are clean.

Unverified:

- `unreadable-file` has no test (there is no portable way to make a file unreadable).
- Windows and Termux behaviour.
- The line reported for a field-level header error is the crate's location (a missing `data.language` reports line 4).

### Step 3 — DONE

Vocabulary and model bodies are parsed, and `ff list vocabulary` works.

New and changed files:

- `src/parse/vocabulary.rs`: the shared line parser for vocabulary and model lines (`parse_vocabulary`, `parse_model`).
- `src/catalog.rs`: `Catalog::load`, `Document`, and `Filter`. `Filter` derives `clap::Args`, so `catalog` depends on clap.
- `Diagnostic::warning`.
- `src/model.rs`: gained `VocabularyEntry`, `ModelEntry`, `Section<T>` and `Body { Vocabulary, Model, NotYetParsed { section_count } }`. `NotYetParsed` is TEMPORARY for text and dialog until step 4.
- `ParsedFile` is now `{ header, body }`. `split_header` keeps per-section lines with real file line numbers (BOM and CRLF verified).
- Fixtures: `tests/fixtures/data/cmn-hans/demo-vocabulary-{eng,pol}-latn.ff`, `tests/fixtures/data/heb-hebr/demo-model-eng-latn.ff` (CRLF), `tests/fixtures/bad/unbalanced-bracket.ff`, `tests/fixtures/bad/model-lines.ff`.

CLI:

- `ff list vocabulary` and `ff list documents` share the filters `--language` (data.language), `--script` (data.script), `--translation` (translation.language; documents without a translation never match) and `--document` (exact id), combined with AND.
- `list documents` now has an ITEMS column: entries for vocabulary and model documents, `-` for text and dialog until step 4.
- `list vocabulary` prints `<document>  <section id>  <phrase> {grammar} [transcription] = tr1; tr2`, aligned. No match prints nothing and exits 0.
- The stderr count line counts diagnostics across all loaded files, not only the filtered ones.

New diagnostic codes:

- warning `vocab-no-translation`: a line with no separator. The entry is KEPT with empty translations. `phrase =` with nothing after it gives no warning.
- error `unbalanced-bracket`: checked per pair (`{}` and `[]`), in the part before the separator, or on the whole line when there is no separator. One error per unbalanced pair; the entry is still kept (best effort).
- warning `model-grammar-tag`: the tag is dropped from the `ModelEntry`.

Empty `{}` and `[]` are stored as `Some("")`.

Decisions:

- SEPARATOR RULE (user decision, replaces "first `=`"): the translation separator is the first `=` outside any `[...]` and `{...}` (separate depth per pair, a stray closer is clamped at 0). Reason: the data has `[=trả]` variant notation (for example in `vie-latn/read-vocabulary-*`); the user chose this over "first `=` anywhere". Acceptance Criterion 4 is updated.

Defect fixed in this step: piping output to a reader that closes early (`| head`) printed `ff: error: Broken pipe`. `src/main.rs` now maps `io::ErrorKind::BrokenPipe` to a quiet exit 0. Side effect: a `check` that found errors but had its pipe closed exits 0. `tests/broken_pipe.rs` has 2 tests (a 50 000-line temp fixture; they fail without the fix).

Verification (re-run by the coordinator): 40 lib unit tests, 2 broken_pipe, 6 check (+1 ignored), 9 list_documents (+1 ignored), 7 list_vocabulary (+1 ignored). All 3 ignored real-data tests pass with `cargo test -- --ignored`. `cargo fmt` and `clippy` are clean.

Real data with the new rule: `ff check` gives `157 files, 34 errors, 1702 warnings`:

- 13 `duplicate-section` (the 4 files recorded under Step 2).
- 21 `unbalanced-bracket`: `heb-hebr/frequency-vocabulary-pol-latn.ff` 2, `spa-latn/top5000-vocabulary-eng-latn.ff` 1, `spa-latn/top5000-vocabulary-pol-latn.ff` 4, `vie-latn/read-vocabulary-pol-latn.ff` 14.
- 1702 `vocab-no-translation` warnings (the `vie-latn/read-*` files use `phrase : gloss` instead of `=`).

The ignored real-data check test (`real_data_directory_only_has_known_errors`) pins: exit 1, only those two error codes, 13 `duplicate-section` in the 4 known files, and 21 `unbalanced-bracket` in the 4 files above. The warning count is not pinned. It must be updated when the data is fixed.

Known gap: a line like `הלחימה [halekhima<span style='mso-spacerun:yes'>  </span>] = the warfare` (HTML residue in `heb-hebr/frequency-vocabulary-eng-latn.ff`, lines 748 and 10984) is now balanced and parses with the HTML inside the transcription. No check flags it.

### Step 4 — DONE

Text and dialog bodies are parsed, and `Body::NotYetParsed` is removed.

Dialog format:

- The title is the first non-blank line starting with `# `.
- A non-indented line `@Name:` (the name is one or more characters before the final colon) starts a named turn. `--:` starts an anonymous turn (speaker None).
- Lines indented by 2 spaces or a tab are the turn body. A blank line ends a paragraph inside a turn.
- An indented line before any turn header is narration. A non-indented line that is not a header ends the current turn and is narration (one item per line). `@A: text` and `@:` are narration.

Types (`src/model.rs`): `Located<T>`, `Text`, `TextSection`, `Turn`, `DialogItem::Turn|Narration`, `Dialog`, `DialogSection`, `Body::Text(Vec<TextSection>)` and `Body::Dialog(Vec<DialogSection>)`. Deviation from the earlier `Section<Text>` sketch: wrapper structs are used instead of a one-element Vec. New file `src/parse/text.rs`, with helpers shared with `src/parse/dialog.rs`.

ITEMS rule (doc comment on `Body::item_count`, which now returns `usize`): text = body lines excluding the title; dialog = turns plus narration lines; vocabulary and model = entries.

No new diagnostic codes for text or dialog (the spec has no such checks); the header and `duplicate-section` checks still apply.

Real ITEMS (hand-checked with awk and grep, pinned by the ignored test `real_text_and_dialog_documents_have_known_item_counts`):

- isaenko-1954 dialog: 16, all narration. The user says the file is unfinished, plain text without speaker lines; no diagnostic by design.
- isaenko-1954 text: 0, and colloquial-2010 text: 0 (sections with empty bodies, unfinished).
- soravia-2002 dialog: 52 (4 sections). soravia-2002 text: 46 (3 sections).
- colloquial-2010 dialog: 27 (5 sections).

Fixtures: `tests/fixtures/data/ind-latn/demo-soravia-text.ff` (CRLF), `tests/fixtures/data/yue-hant/demo-colloquial-dialog.ff` (CRLF, `# 交際`, `@Carmen:`, a `--:` turn), `tests/fixtures/data/cmn-hant/demo-dialog-speakerless.ff`.

### Step 4b — DONE (alignment with the PhraseForge format skills)

User rule: where the PhraseForge format skills and the code differ, the skills' format wins when in doubt.

- Notes: a trailing `(...)` on the translation side is split into `notes: Vec<String>` (the last `(` starts the notes, split on `;`, empty pieces dropped; a `)` without `(` means no notes). `translations` no longer contain the notes. `的 [de] = (used after an attribute)` has empty translations plus one note and gets no warning. `list vocabulary` prints notes after the translations as ` (a; b)`; the sample `hsk-2025  1  的 [de] = of; ~'s (possessive particle)` is produced exactly. This SUPERSEDES assumption (d) and the notes part of criterion 6.
- An empty `{}` grammar is None; an empty transcription `[]` stays `Some("")`.
- A dialog speaker name may contain `:` (`@A: x:` is a turn with speaker `A: x`).

Separator decision, restated (user): the translation separator is the first `=` outside `[...]` and `{...}`. The user states the skills' plain "first `=`" rule is wrong in this case and the implementation is correct. Files that do not match the skills' format may be genuinely broken and are reported by `ff check`; the parser is not loosened for them.

Verification (re-run by the coordinator): 47 lib unit tests, 2 broken_pipe, 6 check (+1 ignored), 9 list_documents (+2 ignored), 7 list_vocabulary (+1 ignored). All 4 ignored real-data tests pass with `cargo test -- --ignored`. `cargo fmt` and `clippy` are clean. Real data `ff check` is unchanged at `157 files, 34 errors, 1702 warnings`. `list vocabulary --language cmn` gives 86 640 lines.

Unverified: Windows and Termux behaviour.

### Step 5 — DONE

Definition files are parsed, `ff list languages|scripts` works, and the code checks are in `ff check`.

Parsing:

- Definition files (plain YAML, extension `.ff`, top-level `type: language|script`, `items: [{code, name, description?}]`) are parsed in the new `src/parse/definition.rs`.
- A bad item gives error `definition-invalid` at its `- ` line and is skipped; valid items are kept. A missing or non-list `items` is `definition-invalid`.
- For broken YAML a small text scan, `declared_kind`, decides between `definition-invalid` and `header-invalid`.
- `src/parse/header_lines.rs` scans the header for the lines of `language:` and `script:` inside the `data:` and `translation:` blocks (fallback: the key's line for flow style).
- `parse_text` now returns `Option<Parsed>` (`Parsed::Document | Parsed::Definitions`).

Model and catalog:

- `src/model.rs`: `DefinitionKind { Language, Script }`, `Origin { path, line }`, `Definition { code, name, description, origin }` with `Language` and `Script` as type aliases of `Definition`, and `Body::entry_count()` (vocabulary and model entries only).
- `src/catalog.rs` holds `languages`, `scripts` and `file_count` next to documents. `src/codes.rs` holds the code checks.
- Definition files are not documents: they are absent from `list documents` and counted in the `N files` summary.

Checks:

- error `duplicate-code`: the same code twice for one kind, within a file or across files. Reported at the second definition's line; the message names the first `path:line`.
- error `undefined-language` and `undefined-script`: header data and translation codes, at the line of the field.
- warning `no-definition-files`: one per kind without definitions, attached to the first `--path` directory with no line.
- Code checks for a kind run only when at least one VALID item of that kind was loaded. Choice: a language file with `items: []` or broken YAML counts as no definitions, giving the warning plus its own `definition-invalid` error instead of an `undefined-*` cascade. The wording says "no ... definition files found".

`ff list languages|scripts` (no filters) prints CODE NAME DOCUMENTS ENTRIES, sorted by code, only declared codes. DOCUMENTS is the number of documents whose `data.language` or `data.script` equals the code (all types). ENTRIES is the vocabulary and model entries of those documents. A code defined twice shows its first definition.

`src/cmd/check.rs` now uses `Catalog` and sorts all diagnostics by path then line. The `no-definition-files` warning sorts by its directory path, so with several `--path` directories it can appear after another directory's diagnostics. Flow-style items (`items: [{...}]`) get the line of the `items:` key.

Fixtures: `tests/fixtures/defs/{languages.ff (CRLF), scripts.ff}`, `tests/fixtures/defs-bad/{within, across (second file CRLF), invalid}`, `tests/fixtures/undeclared/undeclared-codes.ff`, `tests/fixtures/defs-languages-only/languages.ff`. Existing check expectations changed because data-only or bad-only runs now add two `no-definition-files` warnings.

Verification (re-run by the coordinator): 67 lib unit tests, 2 broken_pipe, 6 check (+1 ignored), 14 definitions, 9 list_documents (+2 ignored), 7 list_vocabulary (+1 ignored) = 105 passed. The 4 ignored real-data tests pass. `cargo fmt` and `clippy` are clean.

Real data:

- Alone: `157 files, 34 errors, 1704 warnings` (13 `duplicate-section`, 21 `unbalanced-bracket`, 1702 `vocab-no-translation`, 2 `no-definition-files`).
- With throwaway definitions built from the codes the data uses (written to a scratch directory, deleted; nothing was written to the data repository): `159 files, 34 errors, 1702 warnings` and NO `undefined-*` errors.
- The data uses exactly 44 distinct language codes and 10 script codes.
  - Languages: apc arb arz aze bul ces cmn dan deu ell eng epo fas fin fra grc heb hin hrv hun ind ita jpn kaz kor lat lit nld pol por ron rus spa srp swe tat tgk tur uig ukr uzb vie yid yue.
  - Scripts: arab cyrl deva grek hans hant hebr jpan kore latn.

Unverified:

- Windows and Termux behaviour.
- A `definition-invalid` location for broken YAML can point one line past the end of a very short file.
- UTF-16 BOM definition files were not tried.

Open item: the real definition files for the user's data do NOT exist yet. The user writes them, or asks for a generated first version.

### Step 6 — DONE

Config layers are implemented in the new `src/config.rs`. `resolve_data_paths(&cli.paths)` is called once at the top of `run` (`src/lib.rs`).

Layers, first non-empty layer wins as a whole:

1. `--path`.
2. `PHRASEFORGE_PATH` (std `split_paths`; unset, empty, or only empty entries = empty layer).
3. `path = [...]` in the TOML config.
4. Otherwise exit 2 with `no data path configured (use --path, PHRASEFORGE_PATH or the config file)`.

Config file location is the pure function `config_file_location(lookup, windows)`, with both OS branches unit-tested and `cfg!(windows)` only at the single real call site: `FF_CONFIG` (non-empty) > Windows `%APPDATA%\ff\config.toml` > `$XDG_CONFIG_HOME/ff/config.toml` > `$HOME/.config/ff/config.toml`. Empty variables count as unset; on Windows `HOME` and `XDG_CONFIG_HOME` are ignored.

Choices:

- The config file is read LAZILY, only when `--path` and `PHRASEFORGE_PATH` are both empty, so a broken config does not break a run that has `--path` or the environment variable. The helper `pick_first_non_empty` takes the file layer as a closure, which makes the laziness testable.
- `FF_CONFIG` pointing to a missing file is not an error; it falls through to the no-path error (pinned by a test).
- A file that exists but cannot be read is an error without a line (untested: there is no portable way to make a file unreadable).
- Unknown keys are ignored (pinned by a test).
- Relative entries in the config resolve against the config file's directory. `--path` and environment entries stay as given (relative to the current directory).
- Invalid TOML or a wrong `path` type gives exit 2 with `<file>:<line>: <message>`. The line is computed from `toml::de::Error::span().start`, because the crate's Display text is multi-line. A TOML error without a span would print no line; this is not triggered.
- New `RunError::Config(ConfigError)`. The `--path` help text now mentions `PHRASEFORGE_PATH` and the config file.

Crate: `toml = "1.2.3"` (lock 1.2.3+spec-1.1.0, MIT/Apache-2.0, rust-version 1.85); `message()` and `span()` were confirmed by compiling.

Tests:

- `tests/common/mod.rs`: `TempDir` and `isolate_environment`, which removes `PHRASEFORGE_PATH`, `FF_CONFIG`, `XDG_CONFIG_HOME` and `APPDATA` and sets `HOME` to a scratch directory so the real environment never leaks in.
- `tests/config.rs`: 15 integration tests: each precedence pair, nothing configured, invalid TOML with line, wrong type with line, unknown keys, missing `FF_CONFIG` file, relative config path run from another working directory, two directories via `join_paths`, empty environment variable, relative CLI and environment paths, default location via `HOME` and via `XDG_CONFIG_HOME` (the last two `cfg(not(windows))`).
- 22 new config unit tests. The existing missing-path tests in `check.rs` and `list_documents.rs` now isolate the environment.
- Totals (re-run by the coordinator): 142 passed, 0 failed, 4 ignored (all 4 pass with `--ignored`). `cargo fmt` and `clippy` are clean.

Manual run with a scratch config and scratch `HOME` (nothing under the real home was touched): the config file, the environment variable and `--path` each list 158 lines (header plus 157 rows). No path gives exit 2 with the message. Broken TOML gives exit 2 with `file:2: unexpected `=` in array, expected value, `]``. `--path` beats a bogus `PHRASEFORGE_PATH`.

Unverified:

- Windows and Termux. The `APPDATA` branch is covered only by unit tests with an injected lookup, and the two `cfg(not(windows))` integration tests have not run on Windows.
- A non-UTF-8 config file was not tested.

### Step 7 — DONE

Mechanism (user-approved): a hidden `ff __complete -- <word>...` (clap `hide`), plus `ff completions bash|powershell` printing a short script to stdout (other shell names are a clap error).

Deviation from the original wording `__complete <kind> [prefix]` (Acceptance Criterion 8 is updated to match): the shell passes ALL words typed so far (up to and including the word being completed; the last may be empty) and Rust decides what to complete. The shell scripts stay tiny and the logic is unit-testable.

Output: one candidate per line, sorted, unique, case-sensitive prefix match. It never prints errors or diagnostics and always exits 0.

Rules:

- Previous word `--language` or `--translation` completes language codes, `--script` completes script codes, `--document` completes document ids, `--path` completes nothing.
- `--flag=value` as a single word (the PowerShell case) returns `--language=heb`-style candidates.
- A last word starting with `-` completes the long flags valid at that point (global and subcommand flags, hidden ones excluded).
- Otherwise subcommand names are completed (clap's `help` included). For `completions` the values are `bash` and `powershell`, from clap's possible values.
- Values come from the loaded data. Language and script codes are the union of declared codes (definition files) and codes used by documents (data and translation). Document ids are distinct. `--path` pairs typed in the words win, then `PHRASEFORGE_PATH`, then the config file.
- The catalog is loaded LAZILY, only when a value position needs it: `complete(words, load_catalog: impl FnOnce() -> Option<Catalog>, root: &Command)`. A unit test passes a panicking loader over 8 non-value positions. Subcommand, flag and `completions` completion therefore works with no data path and with a broken config, and is instant (0.08 s total, debug build). A failed load for a value position prints nothing.

Defect found by verification and fixed in this step: before the lazy-load fix, `ff __complete -- list ''` printed nothing when no data path was configured.

Files: `src/cmd/complete.rs`, `src/cmd/completions.rs` (consts `BASH_SCRIPT` and `POWERSHELL_SCRIPT` via `include_str!`, and `print_script`), `src/cmd/scripts/ff.bash`, `src/cmd/scripts/ff.ps1`, `src/cli.rs` (`Command::Completions` and `Complete`, a `Shell` ValueEnum, and `command_tree()`, which calls `build()` so the global `--path` shows in subcommands), `src/lib.rs` (the new commands resolve no data path), `tests/complete.rs` (14 tests), and 19 unit tests in `complete.rs`.

clap API confirmed by compiling against clap 4.6.10: `build`, `get_subcommands`, `get_arguments`, `get_positionals`, `find_subcommand`, `has_subcommands`, `get_name`, `is_hide_set` (Command, Arg, PossibleValue), `Arg::get_long`, `get_action().takes_values()`, `get_possible_values`.

Bash script: fills `COMPREPLY` with a `while read` loop over `<(...)`, with no `mapfile`, no `@Q` and no unquoted expansion. It is registered with `complete -o default -F _ff ff` (file completion fallback). Limitation: bash splits `--flag=value` into separate words, so only `--flag value` completes values in bash.

Usage fix found during verification: on macOS bash 3.2, `source <(ff completions bash)` silently defines nothing. The script now documents `eval "$(ff completions bash)"`, verified end to end under bash 3.2.57: `ff list voc` gives `vocabulary`; `--language ""` against the test fixtures gives `cmn eng heb ind pol yue`; an empty position gives `check completions help list`.

Tests (re-run by the coordinator): 175 passed, 0 failed, 4 ignored (all 4 pass with `--ignored`). `cargo fmt` and `clippy` are clean. Three bash tests are `#[cfg(unix)]` and skip with an explicit message if bash is not on PATH (no skip here). The bash tests were proven able to fail by mutating the script slice.

Real data (read-only): `--language he` gives `heb`; `--document ch` gives `chayat-2007` and `chernjavskaja-2012`; `--document ''` gives 108 ids; `--script ''` gives `arab cyrl deva grek hans hant hebr jpan kore latn`.

Timing: value completion parses all 157 files, about 2.1 s in a debug build (CPU bound), and about 1.3 s wall / 0.24 s CPU in one cold release run (not re-measured). It is not optimised.

Unverified:

- The PowerShell script, both syntax and behaviour (`pwsh` is not installed here).
- Windows PowerShell 5.1 may drop empty-string arguments to native commands (from memory, unconfirmed), so the trailing `''` for "cursor after a space" may not reach `ff` there.
- The usage comment `ff completions powershell | Out-String | Invoke-Expression` is unconfirmed.
- Interactive bash TAB (readline and `COMP_WORDBREAKS`): the tests set `COMP_WORDS` and `COMP_CWORD` by hand.
- Bash 5, Windows and Termux.

Open follow-up: value completion latency (a header-only loader would make it fast).

### Step 8 — DONE

Version check:

- `tests/version.rs` has 4 tests. `--version` output is exactly `ff 2026.12.0\n` (compared with `CARGO_PKG_VERSION`, run through `CARGO_BIN_EXE_ff`), and `package_version_is_calver` checks the package version.
- `is_calver` is a pure function inside the test file, not in `src/`, because nothing in the product needs it. Format YYYY.M.PATCH: a four-digit year >= 2026, a month 1..=12 without a leading zero, and a numeric patch without a leading zero except `0`. It is tested with valid and invalid cases: 2026.01.0, 2026.13.0, 26.12.0, 2026.12, 2026.12.00, 2026.12.0-rc1, 2026.0.0, 2025.12.0, 2026.12.0.1, the empty string, `+1` and others.
- The version stays `2026.12.0`.

CI: `.github/workflows/ci.yml` is a DRAFT. It has never run on GitHub: no remote exists and nothing was pushed.

- Triggers: push (main), pull_request, workflow_dispatch. `permissions: contents: read`. A concurrency group per ref with cancel-in-progress for all events (a newer push to main also cancels an older main run; the simple per-ref form was chosen). `CARGO_TERM_COLOR: always`.
- Job `test`: matrix ubuntu-latest and windows-latest (fail-fast false). Steps: `actions/checkout@v7`, `dtolnay/rust-toolchain@v1` with `toolchain: stable`, `cargo test --locked`, `cargo build --release --locked`, then `actions/upload-artifact@v7` uploading `ff-linux-x86_64` (`target/release/ff`) and `ff-windows-x86_64` (`target/release/ff.exe`) with `if-no-files-found: error`.
- Job `android` (ubuntu-latest): `CARGO_BUILD_TARGET=aarch64-linux-android`, the Rust target added through the toolchain action's `targets:` input, and the runner image's preinstalled NDK (`ANDROID_NDK_LATEST_HOME`, documented in the runner images readme, read via the GitHub API). Cargo is pointed at `toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang` through `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER`. There is no cargo-ndk, because the crate has no C dependencies. It builds only and uploads `ff-android-aarch64`. Tests are not run on Android (criterion 10); the first real run in Termux is manual.
- Not included: release or tag automation, cache, secrets, a publishing step, a macOS job (none requested).

Verified by the coordinator:

- Tags v7 exist for `actions/checkout` and `actions/upload-artifact` (`git ls-remote`).
- The `upload-artifact@v7` action.yml has the inputs `name`, `path` and `if-no-files-found`.
- `checkout@v7` runs on node24.
- `dtolnay/rust-toolchain@v1` has the inputs `toolchain` and `targets`.
- The workflow YAML parses (jobs `test` and `android`).
- Tests: 179 passed, 0 failed, 4 ignored (all 4 pass with `--ignored`). `clippy` is clean. `cargo build --release --locked` succeeds and `target/release/ff --version` prints `ff 2026.12.0`.

Unverified:

- Nothing ran on Windows or Linux CI, or on Android.
- The NDK linker path name and API level 24 come from knowledge of the NDK layout and were not checked against the runner's NDK.
- Whether `ubuntu-latest` provides `ANDROID_NDK_LATEST_HOME` at run time.
- No actionlint run (not installed).
- Whether The Home Depot has CI requirements (approved actions, runners, secure-CI scanning) that apply to this repository is unknown. The draft assumes plain github.com hosted runners and public actions.
- The Android, Linux and Windows rustup targets are absent locally, so a cross `cargo check` was not run.

Next: B3 validation, then B4 documentation review (README, CHANGELOG, CI review) and B5 closeout.

## Validation

Validation ran against the debug build with `--locked`, by an independent tester plus coordinator re-runs. Facts below are as reported to the technical writer; the technical writer re-ran only the help output and the README samples (see Documentation Review).

Commands and results:

- Build: ok.
- `cargo test --locked`: 179 passed, 0 failed, 4 ignored (lib 108, broken_pipe 2, check 6 + 1 ignored, complete 14, config 15, definitions 14, list_documents 9 + 2 ignored, list_vocabulary 7 + 1 ignored, version 4).
- `cargo test --locked -- --ignored`: 4 of 4 pass. They are the four real-data tests, marked `#[ignore]` because they need the user's real data directory at a hard-coded absolute path, so they run only on the author's machine; that is the reason for every skip.
- The 3 bash completion tests ran (bash 3.2.57); none were skipped.
- `cargo clippy`: 0 warnings, no allow attributes.
- `cargo fmt --check` FAILED once (`tests/version.rs`, long lines) and was fixed with `cargo fmt`; it is now clean.

Acceptance criteria: AC1 to AC10 were each exercised with a concrete command against the real release binary:

- `list documents` on the real directory: 157 rows sorted by path.
- Vocabulary filters on the real directory: `--language heb` 31219 lines; `--language cmn --translation eng --document hsk-2025` 24346 lines.
- `check` exit codes 0, 1 and 2 and the summary grammar.
- All 12 diagnostic codes in the spec were triggered, plus `unreadable-file` (via `chmod 000`).
- BOM plus CRLF files are clean. Invalid UTF-8 in a vocabulary body and in a definition file, a UTF-16 BOM and an empty file all produce no panic.
- `.txt` files are ignored. A directory symlink is not followed.
- Config layers, including a relative path in the config run from `/`, XDG over HOME, `FF_CONFIG` over XDG, bad TOML giving file:line with exit 2, and bad TOML plus `--path` still working (lazy read).
- Bash 3.2 completion through `eval "$(ff completions bash)"`.
- `ff --version` prints `ff 2026.12.0`. `ci.yml` parses. A broken pipe (`| head`) prints nothing on stderr.

Real data totals: `157 files, 34 errors, 1704 warnings`, exit 1.

Other checks:

- Call sites: 80 public items, 0 without a non-test use (clap-derive items are consumed by the derive; `parse_document` is `#[cfg(test)]` only).
- Cross-platform scan: no `std::os::unix`, `O_NOFOLLOW`, `fchmod`, `fcntl`, `termios`, `geteuid`, `mode()` or `PermissionsExt`. `cfg!(windows)` appears once (`src/config.rs`, both branches unit-tested). `cfg(not(windows))` and `cfg(unix)` appear only in tests.
- Hygiene: no stray files; `.agent/` and `target/` are ignored; `Cargo.lock` is not ignored; the forbidden-name grep is clean (only the three hard-coded real-data paths in the ignored tests).

Defects found by validation and fixed during this phase:

1. `cargo fmt` in `tests/version.rs`.
2. `.gitattributes` now also has `src/cmd/scripts/*.bash text eol=lf`, because the bash script is embedded with `include_str!` and would get CRLF on a Windows checkout with autocrlf.

Findings left as known limitations:

- A line with an unclosed bracket before `=` gets BOTH `unbalanced-bracket` and `vocab-no-translation`. The warning text says "no ' = translation'" although a `=` exists inside the bracket. This is consistent with the separator rule, but the message may confuse.
- `ff check ... | head -1` exits 0 because of the broken-pipe handling (documented in step 3).
- No model document exists in the real data; models are verified with fixtures only.
- Value completion latency: about 2 s in a debug build and 1.3 s in a cold release run on the real data. A header-only loader is an open follow-up.
- The real definition files for the user's data do not exist yet.

Unverified: Windows, Termux, the Android build, the `ci.yml` run on GitHub (no remote exists), the PowerShell script (`pwsh` is absent), the `broken_pipe` tests on Windows, interactive bash TAB, bash 5, and any Home Depot CI requirements.

## Documentation Review

Docs checked: `README.md` (new), `CHANGELOG.md` (new), `specs/mission.md`, `specs/tech-stack.md`, `specs/roadmap.md`, `.github/workflows/ci.yml`.

### Changelog entries

Single artifact, root `.` (no `### Artifacts` table in `specs/tech-stack.md`, so the implicit default applies: one artifact, `CHANGELOG.md`).

| File | Section | Entry |
| --- | --- | --- |
| `CHANGELOG.md` | Added | `ff list documents\|vocabulary\|languages\|scripts`, with `--language`, `--script`, `--translation` and `--document` filters on `documents` and `vocabulary`. |
| `CHANGELOG.md` | Added | `ff check` reports problems in `.ff` files as `path:line: error\|warning[code]: message`, with a summary line and exit codes 0, 1 and 2. |
| `CHANGELOG.md` | Added | Language and Script definition files (plain YAML with the extension `.ff`), used to check the language and script codes in data files. |
| `CHANGELOG.md` | Added | Configuration of the data path through `--path`, `PHRASEFORGE_PATH` and `path = [...]` in `config.toml` (`FF_CONFIG` selects the config file). |
| `CHANGELOG.md` | Added | Tab completion for Bash through `ff completions bash` (the PowerShell script exists but is not verified). |
| `CHANGELOG.md` | Added | CalVer version `2026.12.0` (`YYYY.M.PATCH`), shown by `ff --version`. |
| `CHANGELOG.md` | Added | A draft GitHub Actions workflow for Linux, Windows and an Android cross-build; it has not run yet. |

### CI review

| File | Needs change | Reason |
| --- | --- | --- |
| `.github/workflows/ci.yml` | no | See the evidence list below. The only action required is to commit `Cargo.lock` and the fixtures. |

Record: {file: `.github/workflows/ci.yml`, needs change: no, reason: it already runs `cargo test --locked` on ubuntu-latest and windows-latest and cross-builds for Android; only `Cargo.lock` and the fixtures must be committed}.

Evidence:

- Triggers are `push` to `main`, `pull_request` and `workflow_dispatch` with no path filters. This is fine for a single artifact.
- `cargo test --locked` and `cargo build --release --locked` need `Cargo.lock` to be committed. `Cargo.lock` exists and is not gitignored (`.gitignore` holds `target/` and `.agent/`), but it is currently UNTRACKED: `git status --short` lists `Cargo.lock`, `tests/` and every other project file as untracked, because the repository has no commit of them yet. A clean checkout lacking `Cargo.lock` would fail both steps.
- The tests need `tests/fixtures` committed. The fixtures contain CRLF bytes; `.gitattributes` has `*.ff -text`, which keeps them intact. `.gitattributes` is also untracked and must be committed together with them.
- The 4 real-data tests are `#[ignore]`, so CI does not need the user's data directory.
- The bash completion tests run on ubuntu-latest; they are `cfg(unix)`, so they are not compiled on windows-latest.
- No new secrets or environment variables are needed (`permissions: contents: read`, `CARGO_TERM_COLOR` only).
- The version is stamped in `Cargo.toml` only (`version = "2026.12.0"`); the workflow does not tag or release.
- The `android` job only builds (`CARGO_BUILD_TARGET=aarch64-linux-android`); it does not run tests.
- The workflow has never run (no remote exists), so it is unverified.

### README drift check

Every command and output sample in `README.md` was run against `target/debug/ff` (built with `cargo build --locked`) from the repository root with the binary on `PATH`:

- `ff --version`, with output `ff 2026.12.0`.
- `ff list documents --path tests/fixtures/data --path tests/fixtures/defs --language cmn`.
- `ff list documents` with no data path configured (home directory and `PHRASEFORGE_PATH`, `FF_CONFIG`, `XDG_CONFIG_HOME` unset): `ff: error: no data path configured (use --path, PHRASEFORGE_PATH or the config file)`, exit 2.
- `PHRASEFORGE_PATH=tests/fixtures/data:tests/fixtures/defs ff list scripts`.
- `ff list vocabulary --path tests/fixtures/data --path tests/fixtures/defs --language cmn --translation eng`.
- `ff list languages --path tests/fixtures/data --path tests/fixtures/defs`.
- `ff check --path tests/fixtures/data --path tests/fixtures/defs` (exit 0; `11 files, 0 errors, 1 warning`).
- `ff completions zsh` (clap error, exit 2) and `eval "$(ff completions bash)"` under bash 3.2.57, completing `ff list voc` to `vocabulary`.
- A config file with an unclosed array gave `<file>:1: unclosed array, expected `]``, exit 2.
- The `--help` text of `ff`, `ff list`, `ff check`, `ff completions` and the four `list` subcommands was read; the flags named in the README match it.

Drift found and fixed while writing: none remained after the samples were re-run (one sample, the `list documents` table, was first written with wrong column alignment and was replaced with the real output).

Not verified: the PowerShell command (marked NOT YET VERIFIED in the README); the CI workflow; Windows, Termux and Android; the config file location lists for Windows and Termux come from the spec and the coordinator's report, not from a run here; the diagnostic code table meanings come from the spec, the fixtures and the coordinator's report (all 13 codes appear in `src/`, checked with `grep`).

### Constitution drift

- `specs/mission.md`: no drift. It says the data is about 157 `.ff` files with a YAML header and `=== chunk-id ===` sections, the user works on Windows, Linux and Android (Termux), and `.txt` files are ignored. All of this matches the implementation: the real data has 157 files, only `.ff` files are parsed, and the code builds for those targets (Android only through the draft CI job).
- `specs/roadmap.md`: no drift. `## Now` holds `parse-list-check` with branch `main` and `specs/features/parse-list-check.md`, matching the spec frontmatter (`branch: main`). The line is removed at B5 by the process.
- `specs/tech-stack.md`: drift in three places (proposed below, NOT applied).

#### Proposed constitution update (needs the user's approval)

The user approved all three proposals on 2026-12-11. They were applied to `specs/tech-stack.md` (version 3).

Versions verified in `Cargo.toml` and `Cargo.lock`: clap 4.6.10 (derive feature), serde 1.0.230 (derive feature), serde_norway 0.9.42, toml 1.2.3 (locked as `1.2.3+spec-1.1.0`).

1. Replace the `## Frameworks & libraries` text "No third-party crates are chosen yet. Crate choices are verified per feature before use." with:

```
- clap 4.6.x with the derive feature: command-line parsing and the command tree used for tab completion.
- serde 1.0.x with the derive feature: deserializing headers, definition files and the config file.
- serde_norway 0.9.x: YAML headers and definition files. Chosen over a deprecated upstream crate and a less recently released fork; it provides error locations (line numbers) for diagnostics.
- toml 1.2.x: the config file; its error spans give the line in config errors.

New crates are still verified before use.
```

2. Add to `## Infrastructure & tooling`:

```
- CI: `.github/workflows/ci.yml` exists as a draft that has never run: `cargo test` on ubuntu-latest and windows-latest, an Android (aarch64-linux-android) cross-build, and uploaded binaries as artifacts.
```

3. In `## Key conventions`, the Config bullet no longer matches the code. Evidence: `src/config.rs` and the README rules. Proposed replacement: "Config: TOML file `config.toml`, located by `FF_CONFIG` if set, else `%APPDATA%\ff\config.toml` on Windows, else `$XDG_CONFIG_HOME/ff/config.toml` or `$HOME/.config/ff/config.toml`. The data path precedence is `--path`, then `PHRASEFORGE_PATH` (shared with other PhraseForge tools; `FF_*` is for settings specific to `ff`), then the `path` list in the config file; the first non-empty layer wins as a whole, and with none configured `ff` fails with exit code 2 instead of using a default. The config file holds `path`, a list of directories searched recursively for PhraseForge data; the environment variable uses the OS path separator." The current text says the config holds `PATH` and falls back to a default; the key is the lowercase `path` and there is no default.

The tab completion bullet (Bash and PowerShell) is only partly implemented: Bash is verified, PowerShell is not. No change proposed until PowerShell is verified.

## Documentation Updates

- `README.md` (new): user documentation for `ff`: build, data format, configuration, commands with sample output, the diagnostic code table, exit codes, tab completion, known limitations and CI. Every sample was run against the binary.
- `CHANGELOG.md` (new): seven `### Added` entries under `## [Unreleased]` (list, check, definition files, configuration, Bash completion, CalVer version, CI draft).
- `specs/tech-stack.md`: constitution update to version 3, approved by the user on 2026-12-11. It names the four crates, adds the draft CI line and corrects the Config bullet. The text is in that file and in the Documentation Review section above; not duplicated here.
- `specs/roadmap.md`: the `## Now` line for `parse-list-check` was removed and `## Now` is `None.`. The version was not bumped.
- `specs/memory.md` (new): five entries:
  - `2026-12-11T18:06:54Z [gotcha] On macOS bash 3.2, `source <(cmd)` silently defines nothing; use `eval "$(cmd)"` (applies to `ff completions bash`).`
  - `2026-12-11T18:06:54Z [gotcha] In zsh an unquoted glob such as `--include=*.ff` in a command fails with "no matches found"; quote it.`
  - `2026-12-11T18:06:54Z [build] `cargo test --locked` and `cargo build --release --locked` in CI require Cargo.lock to be committed.`
  - `2026-12-11T18:06:54Z [env] With rustc 1.97, `cargo init` picks edition 2024.`
  - `2026-12-11T18:06:54Z [domain] `serde_norway::Error::location()` gives the file line of a YAML header error when the header starts on line 1 (src/parse/header.rs).`
- `.gitattributes`: `src/cmd/scripts/*.bash text eol=lf` was added during validation (the bash completion script is embedded with `include_str!`).
- `README.md` wording fix: a text or dialog section may start with a `# title` line; the title is optional.
