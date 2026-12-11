---
title: Export vocabulary to CSV, edit documents, consistent selection options
kind: feature
status: done
version: 2
updated: 2026-12-11
branch: main
---

## Problem / Motivation

The user must turn a vocabulary `.ff` document into a tab-separated CSV for flashcards, from any current directory, without typing the path of the `.ff` file. The user must also be able to open a document in their own editor (Emacs, configured in the config file) the same way. The user wants ONE consistent set of options across ALL commands ("ergonomics: consistent and easy to remember"; a requirement for every command).

Today only `list documents` and `list vocabulary` have filters, and they are long-only. `check` has none, and `--path` has no short form. The README must also be completed: mission, configuration, tab completion for Bash and PowerShell, data file formats and the new commands. It currently says the tool is read-only and has no mission section.

Decisions by the user:

- A positional DOCUMENT id (also `-d/--document`) narrowed with the same filters: `-l/--language`, `-t/--translation`, `--script` (long only).
- `-p` is the short form of `--path`.
- One shared selection set on `list documents`, `list vocabulary` and `check` (DOCUMENT and filters only). `export` and `edit` use the same options but take the document TYPE as a required first positional argument (see "Design change" below). Existing long options keep working.
- Export output: no `-o` means stdout; `-o FILE`; `-o DIR/` (a directory) writes `<basename of the .ff with extension .csv>` inside it. An existing file is never overwritten without `--force` (exit 2).
- Sections: `-s/--section ID`, repeatable AND comma-separated. Selected sections are written in FILE order. A selected id matches ALL sections with that id (the real data has such duplicates). An unknown id is an error that lists the available ids (the first 20 plus the total).
- Editor choice: `--editor CMD` > env `FF_EDITOR` > `editor` in `config.toml` > env `VISUAL` > env `EDITOR` > error with exit 2 naming all places. The config `editor` is a string or an array of strings (program plus arguments). There is no shell parsing anywhere. The `--editor`, `FF_EDITOR`, `VISUAL` and `EDITOR` strings are split on ASCII whitespace without quote handling (program paths with spaces must use the config array form). The file path is appended as the last argument. `ff` waits and exits with the editor's exit status (1 if the editor was killed by a signal). If the editor cannot start, exit 2 naming the program and the layer.

The user approved this spec and the nine assumptions (a) to (i) below, unchanged, on 2026-12-11.

Design change after step 3 (confirmed by the user, 2026-12-11). Reasoning: the same document id normally exists in several types (vocabulary, text, model, inflection tables); the same data may exist in several scripts (for example Turkic languages in Cyrillic, Latin and Arabic) and be translated into several languages. The user wants to choose the right document without specifying every parameter. Decisions:

1. `export` and `edit` take the document TYPE as a REQUIRED positional first argument: `ff export TYPE [DOCUMENT]`, `ff edit TYPE DOCUMENT`. TYPE is one of the parser's types: `vocabulary`, `text`, `dialog`, `model`. There is no default type (the user prefers it compulsory). A missing or unknown TYPE is exit 2 with a usage error listing the valid types. Inflection tables are not a type in the parser yet: out of scope, future.
2. The narrowing options stay: `-l/--language`, `-t/--translation`, `--script`; `-d/--document` stays an alternative spelling of the DOCUMENT id (giving both is still an error).
3. Ambiguity is no longer an error for `export` and `edit`: when DOCUMENT and the filters match several documents of that type (other scripts or translations), the FIRST by path order is used. This supersedes step 3's vocabulary preference and the "ambiguous" error with its type column for these commands (the type is now explicit). Zero matches stays exit 2 with the NoMatch text.
4. Clarity: before writing, `export` always prints one stderr line naming what is exported; `edit` prints the same line before launching the editor. The line carries type, id, data language-script, translation language-script (or `-`), path, and, when more than one document matched, the number of extra matches.
5. `export` with no DOCUMENT exports ALL documents of that type that match the filters. This needs `-o DIR/` (one CSV per document, named `<basename of the .ff>.csv`); stdout is refused with exit 2, and `-o` pointing to a file is exit 2. One stderr line per exported document. An existing file is not overwritten without `--force`. With a DOCUMENT given, the stdout, `-o FILE` and `-o DIR/` rules are unchanged. `edit` requires the DOCUMENT (opening all matches makes no sense): a missing id is exit 2.
6. Exportable types: `vocabulary` and `model`. A model exports with the same 5 columns and an EMPTY Grammar column (same header, same `# === id ===` section comment rows, same joining rules). `text` and `dialog` are exit 2 with a clear message that they have no CSV format. `edit` works for every type.
7. `check`, `list documents` and `list vocabulary` keep the shared optional DOCUMENT and filters unchanged (no TYPE argument). `-s/--section` stays planned for `export` and `list vocabulary`.

Assumptions (the user may change any of these at approval):

- (a) Giving both DOCUMENT and `-d` is a usage error (clap `conflicts_with`, exit 2) even when both values are equal.
- (b) SUPERSEDED for `export` and `edit` by the design change (the first match is used and there is no ambiguity error). It described the ambiguity message that named only the filters whose values differ among the candidates; step 3 implemented it and step 3b removes it.
- (c) The section comment row is one cell, with no trailing TABs.
- (d) Zero matching documents: `list` exits 0 with no output (quiet filter); `check`, `export` and `edit` exit 2.
- (e) `-s/--section` is also added to `list vocabulary` for consistency. This is an addition under the user's consistency requirement and may be struck.
- (f) `-o X.ff --force` could overwrite a data file. There is no guard beyond refusing to overwrite without `--force`.
- (g) A TAB inside any field is replaced by one space in the CSV.
- (h) `edit` has no section or line jumping.
- (i) On Windows an editor that exists only as `.cmd` or `.bat` must be named with its extension. The behaviour of the standard library's program lookup is UNVERIFIED.
- (j) "First" means first by path order (the catalog's document order, sorted by path).
- (k) The stderr identification line is printed even when stdout is a terminal.
- (l) Export-all whose filters match nothing exits 2 (NoMatch text), not 0.
- (m) CORRECTED in step 3b: a DOCUMENT id equal to a type name works after TYPE (`ff export vocabulary vocabulary`). A lone `ff export vocabulary` is read as the TYPE (export-all, no DOCUMENT). `-d` also works.
- (n) Added in step 4 (the spec was silent): on `list vocabulary` a `-s` id is an error (exit 2) only if NONE of the matched vocabulary documents has it. With one matched document the text equals export's; with several it is `section 'zzz' not found in the 3 selected documents; section ids: <union of ids>`. Zero matched documents exits 0 as before, with no section error. Only vocabulary documents are candidates in `list vocabulary`.
- (o) Added in step 5: a document-less `ff export text` names the first matched document in its "no CSV format" error (minor wording wart, kept).

## Acceptance Criteria

1. Selection options exist with the same names on `list documents`, `list vocabulary`, `check`, `export` and `edit`: positional DOCUMENT, `-d/--document`, `-l/--language`, `-t/--translation`, `--script`. `export` and `edit` additionally take a required positional TYPE before DOCUMENT (criterion 3). `-p` is accepted wherever `--path` is. Old long options are unchanged. DOCUMENT together with `-d` is exit 2.
2. `ff check` with a selection loads ALL files (code checks need every definition file) but prints only the diagnostics of files that belong to matching documents plus the run-level `no-definition-files` warnings. It drops diagnostics of definition files and of files whose header cannot be parsed. The summary is `M of N files, E errors, W warnings`. The exit code counts only printed errors. Zero matches is exit 2. Without a selection the output is unchanged.
3. `ff export TYPE [DOCUMENT] [filters]` (TYPE is required: `vocabulary`, `text`, `dialog` or `model`):
   - Missing or unknown TYPE: exit 2 with a usage error that lists the valid types.
   - Zero matches among documents of that type: exit 2 with the NoMatch text and a hint to run `ff list documents`.
   - Several matches: no error; the FIRST by path order is exported. The stderr line (criterion 3a) ends with `; <N> more match, narrow with --language/--translation/--script`, where N is the number of other matches.
   - With a DOCUMENT: output goes to stdout, `-o FILE` or `-o DIR/` (criterion 5).
   - No DOCUMENT: exports ALL documents of that type that match the filters, and only with `-o DIR/` (one CSV per document, named `<basename of the .ff>.csv`). Stdout, or `-o` pointing to a file (no trailing separator, or an existing non-directory), is exit 2 with a clear message. Filters that match nothing are exit 2. Until step 5 lands, the no-DOCUMENT case ends with the clear error for every output.
   - 3a. Before writing, `export` prints one stderr line per exported document: `exporting <type> <id> (<data lang-script> -> <translation lang-script or ->) <path>`, plus the extra-match suffix above when more than one document matched. The exact format is fixed in step 3b; it must carry type, id, data and translation language-script, path and the extra-match count. The line is printed even when stdout is a terminal.
3b. Exportable types: `vocabulary` and `model`. `text` and `dialog` are exit 2 with a message that they have no CSV format (replaces the `NotVocabulary` message `export supports vocabulary documents only (<id> is a <type>)`). A model exports with the same 5 columns, an EMPTY Grammar column, the same header, `# === <section id> ===` rows and joining rules.
4. CSV format: UTF-8 without BOM, LF line endings (also on Windows), TAB-separated, header `Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes`.
   - For each exported section there is a row `# === <section id> ===`, then one row per entry: Phrase; Grammar or empty (always empty for a model); Transcription or empty; translations joined with `; `; notes joined with `; `. Empty cells keep their tab.
   - Entries without a translation export an empty Translation cell.
   - There is no quoting. A TAB inside a field becomes a space.
   - Only `vocabulary` and `model` documents export (criterion 3b).
   - Output is buffered and flushed. A closed stdout pipe keeps the existing quiet exit 0.
5. Output rules for `-o` and `--force` are as decided above, with the export-all rule of criterion 3 (`-o DIR/` required, one stderr line per document). The parent directory of a new file must exist (no implicit mkdir).
6. `-s/--section` semantics are as decided above, also on `list vocabulary`.
7. `ff edit TYPE DOCUMENT [filters]` (TYPE and DOCUMENT both required; a missing id is exit 2; TYPE is any of the four types) opens the file with the chosen editor following the layer order, and works from any directory. Several matches use the first by path order, and the same stderr identification line as `export` (criterion 3a) is printed before the editor starts.
   - `emacsclient -n FILE` style commands work (they return at once, exit 0).
   - The editor's exit status is propagated.
   - Error messages: ``no editor configured (use --editor, FF_EDITOR, `editor` in <resolved config path>, VISUAL or EDITOR)`` and `cannot start editor '<program>' (from <layer>): <os error text>`.
   - A bad `editor` value in `config.toml` does not break `ff list`, and a bad `path` does not block the editor lookup.
8. Tab completion:
   - `export` and `edit` appear.
   - For `export` and `edit`, the first positional completes the TYPE names; the second completes document ids of that type.
   - DOCUMENT completes document ids, narrowed by already typed `-l`, `-t` and `--script`.
   - `-s` completes section ids of the document when the typed words resolve to exactly one; it completes only the piece after a comma and keeps the typed prefix.
   - Short options work in the completer, including attached values like `-lheb` and `-p`.
   - `-o` and `--editor` offer nothing (shell file completion fallback).
   - The Bash and PowerShell scripts are unchanged.
9. `README.md` documents: the mission, build, configuration (`--path`, `PHRASEFORGE_PATH`, `config.toml` locations on Linux, macOS, Termux and Windows, the `editor` key, `FF_EDITOR`, `--editor`, `VISUAL` and `EDITOR`), tab completion setup for Bash and for PowerShell (PowerShell stays marked NOT YET VERIFIED unless verified), the data file formats (header, sections, vocabulary, model, text and dialog bodies, language and script definition files, the CSV format), every command with real sample output, a short flags table and exit codes. It no longer says the tool is read-only.
10. Tests are offline and fast. Every new function, type and config key has a non-test call site. The real data directory is used read-only.

## Approach

Memory consulted: grep -E 'csv|export|editor|config' specs/memory.md — 0 hits; grep -E 'gotcha|build' — 3 entries, none relevant

New modules:

- `src/select.rs`:
  - `Selection` replaces `catalog::Filter`: positional `id` conflicting with `-d/--document`, plus `-l`, `-t` and `--script`, and a `matches` method.
  - `resolve_one(&Catalog, &Selection) -> Result<&Document, ResolveError>`, with `ResolveError { MissingId, NoMatch, Ambiguous { id, candidates, narrow_with } }` (as built in step 3).
  - Design change (step 3b): `export` and `edit` take a type-first selection (a required TYPE positional of the parser's types, then the shared `Selection`). `resolve_one` is replaced for these commands by `resolve_first`, which filters by type and returns the matches in path order: the first plus the extra matches (export-all will use all of them). It is implemented in step 3b. `Ambiguous` and its type column and vocabulary preference are dropped. `check` keeps its own use of `Selection`.
  - `SectionArgs { ids }` with `-s/--section` and `value_delimiter=','`, and `select_sections`, which keeps file order.
- `src/csv.rs`: a pure `write_vocabulary(out, &[&Section<VocabularyEntry>])`. There is no options type (YAGNI). Step 3b adds the model writer with the same columns and an empty Grammar column.
- `src/output.rs`: `OutputTarget { Stdout, File }`, `target_for(Option<&Path>, source)`, and `open(target, force)`, which uses `OpenOptions::create_new` so an existing file is refused atomically and `File::create` with `--force`.
- `src/editor.rs`:
  - `EditorSource { Flag, FfEditor, Config(PathBuf), Visual, Editor }` and `EditorChoice { program, args, source }`.
  - `choose_editor(flag, lookup, config)`, with the environment and config injected like `config_file_location`.
  - `launch`, via `Command::new(program).args(args).arg(path).status()`, and `exit_code_of(Option<i32>) -> u8`.
- `src/config.rs` gains `read_config_editor()`, with a separate `EditorKeys { editor: Option<EditorSetting> }` and `#[serde(untagged)] enum EditorSetting { Program(String), Command(Vec<String>) }`. It is read separately from `path`, so a bad `editor` does not break `list` and a bad `path` does not block the editor lookup.
- `src/cmd/export.rs` and `src/cmd/edit.rs`, new `RunError` variants (all exit 2), and `Outcome::EditorExited(u8)` mapped in `main.rs`.

Clap facts read in the vendored clap 4.6.10 source: `conflicts_with` yields an ArgumentConflict with the usage exit code 2, `value_delimiter` splits on commas, and `global` args exist. VERIFIED in step 4: a repeated `Vec<String>` option with `value_delimiter(',')` appends across repeats and splits on commas. VERIFIED in step 1 by compiling: `short = 'p'` works on the global `--path` (see the Step 1 notes). UNVERIFIED until compiled: serde's untagged error message quality.

Windows editor launch (all UNVERIFIED, from memory): a bare name is searched on PATH with `.exe` added; `.cmd` and `.bat` are not tried for a bare name; since about Rust 1.77 `.cmd` and `.bat` run through cmd.exe with argument escaping, and arguments that cannot be escaped give InvalidInput.

Behaviour notes:

- `check` with a selection and the `M of N files` summary are as in the criteria.
- Zero matches and a successful `edit` print no hint.
- `export` keeps the stderr count line like `list` (step 3 behaviour). It stays next to the identification line: it is printed after the CSV, counts only the exported document's diagnostics, and is printed only when non-zero.
- Type-first (design change): TYPE is required and has no default. For `export` and `edit` several matches are not an error; the first by path order is used and the stderr identification line reports the number of extra matches. Inflection tables are not a parser type yet and are future work.

Ergonomics table after the change:

| Scope | Options |
| --- | --- |
| All commands | `-p/--path DIR` repeatable and global (env `PHRASEFORGE_PATH`, config `path`); `-h`; `-V` |
| `list documents`, `list vocabulary`, `check` | optional positional DOCUMENT, `-d/--document`, `-l/--language`, `-t/--translation`, `--script` |
| `export`, `edit` | required positional TYPE (`vocabulary`, `text`, `dialog`, `model`), then DOCUMENT (optional for `export`, required for `edit`), `-d/--document`, `-l/--language`, `-t/--translation`, `--script`; several matches use the first by path order |
| `list vocabulary`, `export` | `-s/--section ID[,ID]` repeatable |
| `export` | `-o/--output FILE\|DIR/` (default stdout; `DIR/` required when DOCUMENT is omitted), `--force`; exports `vocabulary` and `model` only |
| `edit` | `--editor CMD` (`FF_EDITOR` / config `editor`, then `VISUAL`, `EDITOR`) |
| `list languages`, `list scripts` | none |
| `completions` | SHELL |

Remaining inconsistencies, accepted and to be documented: `-s` means section (not script); zero matches exit 0 for `list` but 2 for `check`, `export` and `edit`; `--translation` matches the language only; `export` and `edit` take a TYPE first while `check` and `list` do not, and `export` and `edit` take the first of several matches while `check` and `list` cover all of them.

Samples (illustrative, hand-derived from the fixtures, NOT run; they will be pinned by tests). `<TAB>` stands for a tab character.

```
$ ff export vocabulary demo-hsk -t eng -p tests/fixtures/data
(stderr) exporting vocabulary demo-hsk (cmn-hans -> eng-latn) tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes
# === v01 ===
你好<TAB>interj<TAB>nǐ hǎo<TAB>hello; hi<TAB>greeting
的<TAB><TAB>de<TAB>of; ~'s<TAB>possessive particle
们<TAB><TAB>-men<TAB><TAB>
# === v02 ===
谢谢<TAB>v<TAB><TAB>thank you; thanks<TAB>
了<TAB><TAB>le<TAB><TAB>completed action marker
(stderr) 0 errors, 1 warning; run ff check
(exit 0)

$ ff export vocabulary demo-hsk -p tests/fixtures/data    (two matches: the first by path order is used)
(stderr) exporting vocabulary demo-hsk (cmn-hans -> eng-latn) tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff; 1 more match, narrow with --language/--translation/--script

$ ff export vocabulary -p tests/fixtures/data    (no DOCUMENT, stdout: refused)
ff: error: exporting all vocabulary documents needs -o DIR/ (a directory); stdout is not supported (exit 2)

$ ff export text demo-hsk
ff: error: text documents have no CSV format (exit 2)

$ ff export demo-hsk
(clap usage error listing the valid types: vocabulary, text, dialog, model; exit 2)

ff: error: section 'v03' not found in demo-hsk (<path>); section ids: v01, v02
ff: error: OUT/x.csv already exists; use --force to overwrite

$ ff check -d demo-hsk -p tests/fixtures/data -p tests/fixtures/defs
tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: "们 [-men]" has no " = translation"
2 of 11 files, 0 errors, 1 warning
```

The `ff check -d demo-hsk` sample above was verified in step 2 (run against the fixtures).

Ordered plan (8 small steps plus step 3b, each runnable, with offline tests on fixtures; the real data is read-only at the end of each step; never write into the user's real data directory or real home):

1. Shared `Selection` on `list` (plus `-p`). Files: `src/select.rs`, `cli.rs`, `cmd/list.rs`, `lib.rs`, `tests/list_*.rs`. DONE.
2. `check` with a selection. Files: `cmd/check.rs`, `tests/check.rs`. DONE.
3. `export` to stdout with the CSV writer, `resolve_one` and the errors. Files: `csv.rs`, `cmd/export.rs`, `tests/export.rs`, fixtures including a file with a TAB inside a field. DONE (its ambiguity error and vocabulary preference are superseded by 3b).
3b. DONE. Type-first export (design change). `ff export TYPE [DOCUMENT]` with a required positional TYPE (`vocabulary`, `text`, `dialog`, `model`; missing or unknown is exit 2 listing the valid types); first-match resolution by path order replaces the ambiguity error and the vocabulary preference (zero matches stays exit 2); the stderr identification line (type, id, data and translation language-script, path, extra-match count; the engineer fixes the exact format here and records it); model export with an empty Grammar column; `text` and `dialog` exit 2 with the no-CSV-format message. DOCUMENT is required in 3b: the no-id export-all case ends with the clear error until step 5. Files: `select.rs`, `cli.rs`, `cmd/export.rs`, `csv.rs`, `tests/export.rs`, fixtures with a model document and with several documents of one id. Tests are updated where step 3 tests expected the ambiguity error.
4. DONE. `-s/--section` on `export` and `list vocabulary`, with a duplicate-id fixture (unchanged).
5. DONE. `-o` and `--force`, and export-all: with no DOCUMENT, every matching document of the TYPE is exported with `-o DIR/` (one CSV per document named `<basename of the .ff>.csv`, one stderr line per document; stdout and `-o FILE` are exit 2; no match is exit 2). Files: `output.rs`, `cmd/export.rs`, with `TempDir` tests.
6. DONE. `edit` and the editor config: `ff edit TYPE DOCUMENT` with TYPE, a required DOCUMENT (missing is exit 2), first-match resolution and the same stderr identification line as `export`. Files: `editor.rs`, `config.rs`, `cmd/edit.rs`, `main.rs`. `tests/common` must also remove `FF_EDITOR`, `VISUAL` and `EDITOR` from the isolated environment so a test can never start a real editor. `#[cfg(unix)]` tests use `true`, `false` and `sh -c 'exit 3'` in the array form; a test with a non-existent program runs on all OSes; the Windows check is manual.
7. DONE. Completion in `cmd/complete.rs`: short options, attached values, TYPE names (first positional of `export` and `edit`), positional DOCUMENT ids (of that type) and `-s` values, with the lazy-load test list updated. Completing positional and section values loads the catalog (about 1.3 s release, 2 s debug). The scripts stay unchanged.
8. DONE. README rewrite and the documentation review by the technical writer.
8b. DONE. `--help` wording fixes (list below), small, with tests. Files: `src/cli.rs` and the tests that pin the help text. The list is in the Step 8 notes, finding group (A).

Risks:

- Windows editor launch (Medium, manual check).
- Hundreds of section ids in one error: truncate to 20 plus the total.
- CRLF `.ff` sources must export as LF (byte-level test).
- Duplicate section ids: each match is exported with its own comment row (tested).
- First-match resolution can silently pick an unintended document (Low): mitigated by the stderr identification line with the extra-match count.
- Export-all writes many files (Low): requires `-o DIR/`, and an existing file is not overwritten without `--force`.
- Huge stdout: use a buffered writer and flush. A broken pipe on stdout keeps the quiet exit 0.
- Termux often has no `EDITOR` set, so the no-editor error must be clear.
- Tests must never launch a real editor.

Security: no Critical, High or Medium findings. One Low: the editor command comes from the environment or config (the same trust as the user's shell; no shell is involved, and the path is passed as one argument).

## Affected Areas

- New: `src/select.rs`, `src/csv.rs`, `src/output.rs`, `src/editor.rs`, `src/cmd/export.rs`, `src/cmd/edit.rs`.
- Edited: `src/cli.rs`, `src/lib.rs`, `src/main.rs`, `src/config.rs`, `src/catalog.rs` (`Filter` removed), `src/cmd/list.rs`, `src/cmd/check.rs`, `src/cmd/complete.rs`.
- Tests: `tests/common/mod.rs`, plus new and updated tests and fixtures.
- Docs: `README.md`, `CHANGELOG.md`.
- Later (documentation review; needs the user's approval): `specs/tech-stack.md` (CLI shape, config keys, naming), `specs/mission.md` (the value proposition mentions export as future work), `specs/roadmap.md` (`export-formats` loses csv).

## Out of Scope

- Other export formats (yaml, json, markdown, html, pdf).
- Exporting text and dialog documents (no CSV format; exit 2). Models do export (step 3b).
- Inflection tables (not a parser type yet; future work).
- A default TYPE for `export` and `edit` (the user wants it compulsory).
- Section or line jumping in `edit`.
- Writing or changing a deck manifest.
- Implicit directory creation.
- Quote parsing in editor strings.
- Running `check` after an edit.
- Guards against `-o` pointing at a `.ff` file.
- Any change to the data files.

## Implementation Notes

### Step 1 — DONE

Baseline before the changes: 179 tests passed, the 4 ignored real-data tests passed, clippy gave 0 warnings and fmt was clean.

The shared `Selection` is in place on `list documents` and `list vocabulary`, and `-p` is the short form of `--path`.

- New `src/select.rs`: `Selection`, with a positional `id` (value name DOCUMENT, `conflicts_with` `document`), `-d/--document`, `-l/--language`, `-t/--translation` and `--script` (long only). It has `matches` (the same semantics as the removed `catalog::Filter`: an AND of the set filters, a document without a translation never matches a translation filter, exact document id from the positional or `-d`), `document_id` and `is_empty`.
- `catalog::Filter` and its tests are removed; `src/catalog.rs` now only loads.
- `src/cli.rs`: `ListKind::Documents|Vocabulary(Selection)`, and `short = 'p'` on the global `--path`.
- `src/cmd/list.rs` and `src/lib.rs` use `Selection`.
- No completer change in this step (it is step 7), and no existing completion test changed.

Clap facts VERIFIED by compiling and running:

- A short option on a `global = true` arg works in subcommands (`ff -p DIR list documents` and `ff list documents -p DIR`).
- A positional plus `conflicts_with` works in a flattened Args struct. `ff list documents demo-hsk -d demo-hsk -p ...` gives exit 2 with clap's own wording `error: the argument '[DOCUMENT]' cannot be used with '--document <DOCUMENT>'` (the usage line shows `<DOCUMENT>`).
- `--help` of `list documents` shows `[DOCUMENT]`, `-d`, `-l`, `-t`, `-p` and `--script` without a short form.
- `ff list languages x` is a usage error with exit 2.
- An unknown positional id gives no output and exit 0.

A repeated `Vec` option appending was verified in step 4. Still UNVERIFIED for later steps: serde untagged error text.

Tests (re-run by the coordinator): 190 passed, 0 failed, 4 ignored (4 of 4 pass with `--ignored`). That is +11 tests: 6 `select.rs` unit tests replacing 4 `Filter` tests, 4 new in `tests/list_documents.rs`, and 5 in `tests/list_vocabulary.rs`. They cover the positional id, `-d`, `-l`, `-t`, positional plus `-t`, `-p` before and after the subcommand, positional plus `-d` giving exit 2, an unknown id giving nothing with exit 0, and the old long options unchanged.

Real data (read-only):

- `ff list documents frequency -l heb` gives 2 rows (eng-latn: 119 sections, 11808 items; pol-latn: 120 sections, 11836 items).
- `ff list vocabulary chayat-2007 -l heb -t pol | wc -l` gives 2022.
- `ff -p <real dir> list documents | wc -l` gives 158.
- The stderr count line is unchanged: `34 errors, 1702 warnings; run ff check`.

Call-site note: `Selection` and `matches` are used by the list commands. `is_empty` and `document_id` are used only inside `select.rs` so far, intentionally: `check` needs `is_empty` in step 2 and `export` needs `document_id` in step 3 (Acceptance Criterion 10 is met once those steps land).

Unverified: Windows, Termux.

### Step 2 — DONE

`ff check` takes a selection: `Command::Check(Selection)`. Without a selection the output is unchanged (it uses `Selection::is_empty`).

With a selection, all files are loaded and checked. `keep_selected` (`src/cmd/check.rs`) builds the set of paths of the `catalog.documents` whose header matches the selection. It keeps a diagnostic if its path is in that set or its code is the run-level `NO_DEFINITION_FILES` (a new constant in `src/codes.rs` that replaces the string literal). Definition files and files with unparsable headers never enter `catalog.documents`, so their diagnostics drop out by construction. The run-level warning is attached to a search directory, so it is the single non-path test.

Summary: `M of N files, E errors, W warnings`, where M is the number of matching documents and N is all files loaded. The noun follows N (`1 of 1 file`). The exit code is 1 only if a printed error exists.

Zero matching documents: the new `RunError::NoMatchingDocument(String)` prints to stderr ``ff: error: no document matches <desc>; run `ff list documents` to see what is available`` and exits 2. `Selection::describe()` (in `select.rs`; it uses `document_id()`, so `-d X` and the positional describe alike; unit-tested) builds `<desc>`, for example `'chayat-2007' with --language heb --translation pol`. Step 3's `export` reuses it.

Real output on the fixtures (run, not derived):

- `ff check demo-hsk -p tests/fixtures/data -p tests/fixtures/defs` prints the warning line `tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: "们 [-men]" has no " = translation"` and `2 of 11 files, 0 errors, 1 warning`.
- With `-t eng`: `1 of 11 files, 0 errors, 1 warning` (only the eng document matches).
- With `-l cmn -t pol`: `1 of 11 files, 0 errors, 0 warnings`.

The `check -d demo-hsk` sample in the Approach (`2 of 11 files, 0 errors, 1 warning`) is correct for `demo-hsk` without `-t`; it is marked "verified in step 2" there. No sample or criterion text pairs `-t eng` with `2 of 11`.

Deviation to note: a selection naming only a file with an unparsable header gives exit 2 `no document matches`. This follows from "can never match"; the spec did not say it explicitly.

Tests (re-run by the coordinator): 202 passed, 0 failed, 4 ignored (4 of 4 pass with `--ignored`); +12: 1 unit test for `describe` and 10 new in `tests/check.rs`, namely positional id, `-t`, `-l` with `-t`, `1 of 1 file`, errors only in a non-selected document (not printed, exit 0), errors in the selected document (printed, exit 1), definition-file diagnostics dropped (defs-bad), unparsable-header diagnostics dropped (bad), `no-definition-files` kept, zero matches giving the exact stderr text with exit 2, and positional plus `-d` giving exit 2. `cargo fmt` and `clippy` are clean.

Real data (read-only):

- `ff check hsk-2025 -l cmn -t eng -p <real dir>` prints the `duplicate-section` errors of the cmn-hans and cmn-hant files, then `2 of 157 files, 11 errors, 2 warnings`, exit 1.
- `ff check chayat-2007 -l heb -t pol -p <real dir>` prints `1 of 157 files, 0 errors, 2 warnings`, exit 0.
- `ff check nosuchdoc -p <real dir>` prints the exit-2 message.
- `ff check -p <real dir> | tail -1` is unchanged: `157 files, 34 errors, 1704 warnings`.

Call sites: `is_empty` and `describe` are used in `src/cmd/check.rs`; `document_id` is used by `describe`. `export` does not use `document_id` yet (step 3).

Unverified: Windows, Termux.

Next: step 3 — `export` to stdout (CSV writer, `resolve_one`, errors).

### Step 3 — DONE

`ff export DOCUMENT` writes the vocabulary CSV to stdout (`src/cmd/export.rs`, `src/csv.rs` `write_vocabulary`). `check` takes the shared selection too (`src/cmd/check.rs`). `resolve_one` and `ResolveError { MissingId, NoMatch, Ambiguous }` live in `src/select.rs`.

Tests (all verified by re-running at the end of step 3; SUPERSEDED by step 3b, whose count is 234 passed): 237 passed, 0 failed (+35 over step 2's 202); the 4 ignored real-data tests pass with `--ignored`; clippy gives 0 warnings; fmt is ok.

Real data (read-only; SUPERSEDED by step 3b where it contradicts the 3b "Real data" list, because `export` now takes a TYPE first):

- `ff export isaenko-1954` exits 0 (after 3b this is a clap usage error, exit 2).
- `ff export frequency` reports `'frequency' matches 23 documents; narrow with --language/--translation/--script:` with a type column.
- `ff export isaenko-1954 -d isaenko-1954` exits 2 (clap conflict; after 3b the TYPE is required first).
- Export of chayat-2007 with `-l heb -t pol` has 2022 data rows, equal to `list vocabulary`.
- Every row of the lingshailuo-1955 export has exactly 4 TABs.

Deviations from the Approach and criteria:

- a. The stderr hint after export counts only the selected document's diagnostics (`E errors, W warnings; run ff check`) and is printed only when non-zero. This differs from `list`, which counts all files.
- b. `RunError::NoMatchingDocument` (step 2) was replaced by `ResolveError::NoMatch`, shared by `check` and `export`.
- c. `export` prefers vocabulary candidates when resolving. The ambiguity message has a type column and, for candidates that differ only by path or type, says `... that differ only by path or type; use --path to choose a data directory:`. A document id with only non-vocabulary matches reports the first by path and then fails with NotVocabulary.
- d. The MissingId text is ``a DOCUMENT id is needed; run `ff list documents` to see the ids``. Acceptance Criterion 3 was updated to this wording.

Unverified: Windows, Termux.

### Design change after step 3

The user changed the approved design for `export` and `edit` after step 3 (2026-12-11; reasoning and decisions are in Problem / Motivation, criteria 3 and 7, Approach and the plan). What is superseded in the step 3 notes above:

- `ff export DOCUMENT` without a TYPE: replaced by `ff export TYPE [DOCUMENT]` with a required TYPE.
- Deviation c (vocabulary preference, the ambiguity message with a type column, the "differ only by path or type" text) and `ResolveError::Ambiguous`: replaced by first-match resolution by path order with an extra-match count in the stderr identification line. Zero matches stays `ResolveError::NoMatch`.
- The `NotVocabulary` failure and its message: replaced by "text and dialog have no CSV format" (exit 2); models now export with an empty Grammar column.
- Assumption (b) (ambiguity message) is superseded for `export` and `edit`.
- The ambiguity and `export frequency` lines in the step 3 "Real data" list describe behaviour that no longer holds after step 3b.
- The no-DOCUMENT case (`MissingId` text) stays until step 5, where it becomes export-all with `-o DIR/`.

The code is not changed by this note: step 3b implements it. `check`, `list documents` and `list vocabulary` are unaffected (decision 7).

### Step 3b — DONE

Type-first export is implemented: `ff export TYPE [DOCUMENT]` with a required TYPE.

Code changes:

- `src/model.rs`: `DocType` derives clap `ValueEnum`.
- `src/cli.rs`: `ExportArgs` has a required positional `doc_type` (value name `<vocabulary|text|dialog|model>`, so the missing-type error lists the valid types), then the flattened `Selection`.
- `src/select.rs`: `resolve_first(catalog, doc_type, selection) -> Result<TypedMatches { first, others }, ResolveError>`. `ResolveError` is now only `NoMatch`. Removed: `Ambiguous`, `MissingId`, `Candidate`, `resolve_one`.
- `src/csv.rs`: `write_model`, sharing `write_sections`, `cells_of` and `write_row` with `write_vocabulary`.
- `src/lib.rs`: `RunError::NotVocabulary` is replaced by `NoCsvFormat { id, doc_type }` and `ExportAllNeedsDirectory { doc_type }`.
- `tests/export.rs` rewritten (18 tests). `tests/broken_pipe.rs` now calls `export vocabulary big` and asserts that stderr is exactly the identification line.
- New fixtures: `tests/fixtures/export/model/demo-model-tab.ff`; `export/multi/{a-cyrl,b-latn,c-latn}/demo-multi.ff` (tur-cyrl -> eng, tur-latn -> eng, tur-latn -> pol); `export/typename/vocabulary-doc.ff`.

Decisions:

1. The stderr line format is `exporting <type> <id> (<data> -> <translation or ->) <path>`, followed by `; N more match` (N = 1) or `; N more matches, narrow with --language/--translation/--script`. It is always printed, before the CSV output. For `text` and `dialog` only the error is printed, because the CSV is rendered in memory first.
2. The step 3 diagnostics hint stays unchanged and is printed after the CSV.
3. Zero matches uses the NoMatch text without the type (`no document matches 'demo-hsk'; run ...`).
4. The missing-id check runs first, so `ff export text` with no id says `needs -o DIR/` rather than `no CSV format`. Step 5 settles the ordering.
5. Assumption (m) is corrected (see the assumptions list): a document id equal to a type name works after TYPE (`ff export vocabulary vocabulary`); a lone `ff export vocabulary` is read as the TYPE; `-d` also works.
6. The stale step 3 items (test count and "Real data" list) are marked superseded where they contradict 3b.

Tests (re-run by the coordinator): `cargo test --locked` 234 passed, 0 failed, 4 ignored (the 4 pass with `--ignored`); clippy 0 warnings; fmt ok.

Real data (read-only):

- `ff export vocabulary isaenko-1954` exits 0 with stderr `exporting vocabulary isaenko-1954 (cmn-hant -> pol-latn) <path>`.
- `ff export vocabulary frequency` picks the first by path (arb-arab, eng-latn) and appends `; 22 more matches, narrow with --language/--translation/--script`.
- `ff export text isaenko-1954` exits 2 with `export supports vocabulary and model documents only (isaenko-1954 is a text); text and dialog have no CSV format`.
- `ff export isaenko-1954` exits 2 with the clap error `invalid value 'isaenko-1954' for '<vocabulary|text|dialog|model>'` and `[possible values: vocabulary, text, dialog, model]`.
- `ff export vocabulary` (no id) exits 2 with `exporting all vocabulary documents needs -o DIR/ (a directory); stdout is not supported`.
- Model fixture export verified: empty Grammar column, tabs kept.

Unverified: Windows, Termux.

### Step 4 — DONE

`-s/--section ID[,ID]` works on `export` and on `list vocabulary`.

Code changes:

- `src/select.rs`: `SectionArgs { ids }` (`-s`, `--section`, value name ID, `value_delimiter(',')`), `select_sections` (keeps file order), `first_unknown` and `section_ids`.
- `src/cli.rs`: `SectionArgs` is flattened into `ExportArgs`; new `ListVocabularyArgs { selection, sections }` for `list vocabulary`. The `check` and `list documents` arguments are untouched.
- `src/lib.rs`: `RunError::SectionNotFound { id, scope, available }`, `listed_ids` and `MAX_LISTED_IDS = 20`.
- `src/cmd/export.rs`: `check_known`.
- `src/cmd/list.rs`: `check_sections_known`; `vocabulary_rows` filters by section.
- `src/cmd/complete.rs` and `tests/complete.rs`: the expected flag lists now include `--section`. Value completion of `-s` stays in step 7.
- Tests: `tests/export.rs` +6, `tests/list_vocabulary.rs` +4. New fixture `tests/fixtures/export/sections/demo-sections.ff`: 25 distinct ids `s01`..`s25` plus a second `s02` (26 sections).

Decisions:

- Several `-s` values form a set: sections are written in file order, no id is written twice, and an id matches every section that has it.
- Only the first unknown id in option order is reported.
- The unknown-section check runs before anything is written: no identification line and no CSV.
- Export error text with 20 ids or fewer: `section 'v03' not found in demo-hsk (<path>); section ids: v01, v02`. With more than 20 ids it lists the first 20, then `... and N more (M total)`.
- `list vocabulary` rule: see assumption (n). With one matched document the text equals export's; with several it is `section 'zzz' not found in the 3 selected documents; section ids: <union of ids>`; zero matched documents exits 0 as before.

Clap fact VERIFIED by running the fixture: a repeated `Vec<String>` option with `value_delimiter(',')` appends across repeats and splits on commas. This assumption is no longer unverified.

Fixture check (run):

- `-s s05,s03 -s s05 -s s01` writes s01, s03, s05 in file order without duplicates.
- The duplicated id `s02` selects both sections (2 comment rows).
- An unknown id on the 25-id fixture exits 2 with `section 'zz' not found in demo-sections (<path>); section ids: s01, ..., s20, ... and 5 more (25 total)`.

Tests (re-run by the coordinator): `cargo test --locked` 244 passed, 0 failed, 4 ignored (the 4 pass with `--ignored`); clippy 0 warnings; fmt ok.

Real data (read-only):

- `ff export vocabulary isaenko-1954 -s nope` exits 2 listing the ids `0, 1`.
- `ff export vocabulary isaenko-1954 -s 1` writes 55 lines (header, one comment row, 53 rows). The 53 rows equal the 53 rows of `ff list vocabulary -d isaenko-1954 -s 1`.
- `ff list vocabulary -d isaenko-1954 -s nope` exits 2.

Unverified: Windows, Termux. The `... and N more (M total)` text is pinned on the fixture only; it was not triggered on real data.

### Step 5 — DONE

`-o/--output` and `--force` work, and `ff export TYPE` without a DOCUMENT exports every matching document into `-o DIR/`.

Code changes:

- New `src/output.rs`: `target_for`, `csv_path_in`, `open`, `open_error`, `is_directory_path`, `require_directory`; 5 unit tests.
- `src/cli.rs`: `OutputArgs { path, force }`, flattened into `ExportArgs`.
- `src/select.rs`: `resolve_all`; `resolve_first` now calls it.
- `src/cmd/export.rs`: `export_all`, `write_file`, `own_diagnostics`, `csv_section_ids`, `no_csv_format`, `has_selected_section`, `check_known_in_any`, `require_directory_for_all`, `check_targets`.
- `src/lib.rs`: `RunError` variants `OutputNotDirectory`, `OutputDirectoryMissing`, `OutputExists { paths }`, `OutputCollision`, `OutputWrite`, and the helper `joined_paths`.
- Fixtures `tests/fixtures/export/all/{a-one,b-two,c-text}.ff`; the same-basename collision case reuses `tests/fixtures/export/multi/`.
- The test `a_type_without_a_document_id_is_refused_until_export_all_has_a_directory` was renamed `export_all_to_stdout_is_refused`.

Decisions:

1. `--force` without `-o` is silently ignored (the help says it is only meaningful with `-o`; tested).
2. `-o FILE` does not create directories: a missing parent gives `cannot write <path>: <os error>`, exit 2. A missing `DIR/` gives `output directory X does not exist`, exit 2.
3. A directory target is `path.is_dir()` or a string ending in `std::path::is_separator` (Unix `/`; Windows `/` and `\`).
4. Writing uses `create_new` without `--force` (AlreadyExists becomes OutputExists) and create plus truncate with `--force`.
5. A single export renders in memory, resolves the target and opens the file, then prints the identification line and writes, so a failed export creates no file and prints no line.
6. Export-all order of checks: resolve all matches (zero is NoMatch); type check (so `ff export text` says no CSV format before any `-o` check); no `-o` gives ExportAllNeedsDirectory; `-o` not a directory gives OutputNotDirectory or OutputDirectoryMissing; section check; render everything; collision check; existing-file check unless `--force`; only then write. A same-name collision is reported even with `--force`.
7. Sections in export-all follow assumption (n): error `section 'zzz' not found in the 2 selected documents; section ids: <union>` (the single-document form when one document matched).
8. A document with none of the selected ids is skipped with the stderr line `skipping <type> <id> (<path>): none of the selected sections exist in it`; one with some of the ids is exported with those. Skip lines print before the collision and existing-file checks, so they can precede an exit-2 error.
9. Export-all prints one identification line per document (no extra-match suffix) and one diagnostics hint summed over the exported documents, silent at zero; skipped documents are not counted.
10. Assumption (f) is honoured: no guard for `-o X.ff --force`.
11. Assumption (o) is added (see the assumptions list).

Tests (re-run by the coordinator): `cargo test --locked` 264 passed, 0 failed, 4 ignored (the 4 pass with `--ignored`); +20 over step 4's 244 (15 in `tests/export.rs`, 5 unit tests in `src/output.rs`). Clippy 0 warnings; fmt ok.

Real data (output under a scratch directory; the real data directory was only read):

- `ff export vocabulary isaenko-1954 -o ./` wrote one CSV named after the `.ff` basename with the extension `.csv`. A rerun exited 2 with `<name>.csv already exists; use --force to overwrite`. With `--force` it exited 0, and the file is byte-identical to the stdout export (`cmp`).
- `ff export vocabulary -l heb -t pol -o all/` wrote 5 files, printed 5 identification lines and one summed hint `3 errors, 0 warnings; run ff check`. A rerun without `--force` exited 2 with `5 output files already exist: ...`.
- `-o nodir/` exited 2 with `output directory nodir/ does not exist`.
- `ff export vocabulary` (no `-o`) exited 2 (needs `-o DIR/`).
- `ff export text` exited 2 (no CSV format).

Known limits and UNVERIFIED:

- Windows and Termux were not run: `\` as a separator in `-o` and `MAIN_SEPARATOR` in the tests are untested.
- The collision check is case-sensitive. On a case-insensitive filesystem `A.csv` and `a.csv` pass it, and the second `create_new` then fails with OutputExists after the first file was written.
- Export-all is not transactional: a write error after the checks can leave earlier files written.
- Completion scripts and the `__complete` flag lists do not know `-o` / `--force` yet (step 7).
- README and CHANGELOG are not updated yet (step 8 and B4).
- During the engineer's smoke run two scratch CSV files were written once to the system temp directory and deleted; nothing was written into the real data directory.

### Step 6 — DONE

`ff edit TYPE DOCUMENT` opens the document in the chosen editor and exits with the editor's status.

Code changes:

- New `src/editor.rs`: `choose_editor`/`choice_of`, `launch`, `exit_code_of`, `EditorSetting::into_words`.
- New `src/cmd/edit.rs` and `tests/edit.rs`.
- `src/config.rs`: `read_config_editor`, `read_editor_setting`, `parse_config_editor`, `read_config_text`, `toml_error`, `split_words`. `editor` is a string or an array of strings, parsed by `EditorKeys` separately from `path`.
- `src/lib.rs`: `RunError::EditNeedsDocument`, `NoEditor`, `EditorStart`; `Outcome::EditorExited(u8)`.
- `src/cli.rs`: `EditArgs` (required TYPE positional, `Selection`, `--editor`).
- `src/main.rs`: `EditorExited` is mapped to the process `ExitCode`.
- `src/cmd/export.rs`: `identification_line(verb, document, others)` is now public and shared with `edit`.
- `tests/config.rs` extended; `tests/common/mod.rs`: `isolate_environment` also removes `FF_EDITOR`, `VISUAL` and `EDITOR`.
- `src/cmd/complete.rs` and `tests/complete.rs`: only `edit` was added to the top-level subcommand list in two expected outputs. Value completion is step 7.

Decisions:

1. Identification line: `editing <type> <id> (<data> -> <translation or ->) <path>`, with export's extra-match suffix. It is printed after resolution and editor choice, so a no-match or no-editor error prints no line.
2. A missing DOCUMENT is checked before the data path is resolved, so it needs no data path.
3. Resolution order: `--editor` > `FF_EDITOR` > config `editor` > `VISUAL` > `EDITOR`. An empty or whitespace-only layer is skipped.
4. Strings are split on ASCII whitespace with no quote handling; an array is used verbatim; the document path is appended last. Non-UTF-8 environment values are converted lossily.
5. The config is read only when `--editor` and `FF_EDITOR` give nothing.
6. An invalid `editor` (empty string, empty array, array starting with an empty string, whitespace-only string) exits 2 with ``<file>: `editor` must be a non-empty string or a non-empty array of strings that starts with the program name`` (no line number). A wrong type reports `<file>:<line>: ...`.
7. A bad `editor` key does not break `list`; a bad `path` does not block the editor lookup.
8. Exit status mapping: 0..=255 is passed through; a process killed by a signal gives 1; any code outside 0..=255 gives 1 (truncation could turn a failure into 0).
9. An unstartable program is named together with its layer. When `cfg!(windows)`, the message adds that `.cmd`/`.bat` editors must be named with their extension.
10. Tests that run a real editor are `#[cfg(unix)]`. `sh -c 'exit 3'` cannot be given as an `--editor` string (whitespace split, no quotes), so those tests use the config array form.

Tests (re-run by the coordinator): `cargo test --locked` 293 passed, 0 failed, 4 ignored (the 4 pass with `--ignored`); +29 over step 5's 264. Clippy 0 warnings; fmt ok.

Real data (harmless editors only; nothing was written to the data directory):

- `ff edit vocabulary isaenko-1954 --editor echo` prints the identification line on stderr and the path last, exit 0.
- `--editor false` exits 1.
- No editor configured exits 2 with ``no editor configured (use --editor, FF_EDITOR, `editor` in <config path>, VISUAL or EDITOR)``.
- `ff edit vocabulary --editor true` (no id) exits 2 with ``editing needs a DOCUMENT id (ff edit vocabulary DOCUMENT); run `ff list documents` to see the ids``.
- A scratch config with `editor = ["echo", "opened:"]` prints `opened: <path>`.
- `FF_EDITOR` beats the config.
- A missing program exits 2 with `cannot start editor 'nonexistent-xyz' (from --editor): No such file or directory (os error 2)`.

Unverified:

- Windows and Termux launch behaviour, including the `.cmd`/`.bat` note (assumption i) and the `cfg!(windows)` message branch.
- An exit status above 255 is covered only by the unit test of `exit_code_of`.
- `\` path handling in tests on Windows.
- A config array whose first element is not an executable only surfaces as the `cannot start editor` error.

### Step 7 — DONE

Tab completion covers the new command shapes. Only the non-test part of `src/cmd/complete.rs` was rewritten; the scripts `ff.bash` and `ff.ps1` and `cli.rs` are unchanged.

Code changes:

- `src/cmd/complete.rs`: an option-aware position walker `Position` keeps the typed positionals, every option value and the option awaiting a value. It understands `-l heb`, `-lheb`, `--language heb` and `--language=heb`. Options before the subcommand are kept (for example `-p DIR export ...`).
- Helper names: `value_kind_of`, `values_of_option`, `parse_option`, `attached_value`, `option_values`, `last_option_value`, `flags`, `typed_positional`, `doc_type`, `filters`, `document_ids`, `section_target`, `section_candidates`; consts `DOC_TYPE_ARG`, `DOCUMENT_ARG`.
- `-` lists short and long flags; `--` lists long flags only (an older test that expected long flags only for `-` was updated).
- TYPE names come from the clap value enum, not a hard-coded list.
- Document ids complete for the DOCUMENT positional (arg id `id`) on `export`, `edit`, `check`, `list documents` and `list vocabulary`. They are narrowed by typed `-l`, `-t` and `--script` (any spelling or order) and, for `export` and `edit`, by the typed TYPE.
- `-d/--document` completes the same ids (also `--document=x` and `-dx`).
- `-s/--section` resolves exactly one document from type, id and filters (strict: a valid TYPE for `export`, only vocabulary documents for `list vocabulary`). It completes only the piece after the last comma, keeps the typed prefix and excludes ids typed in the same argument: `v01,v0` offers `v01,v02`; `-ss1,` offers `-ss1,s2`; `--section=s1,s` offers `--section=s1,s2`. Zero or several matching documents, or no id typed, give nothing. `text` and `dialog` have no section ids.
- `-o/--output`, `--editor` and `-p/--path` offer nothing in all attached forms; `--force` takes no value.
- `typed_paths` reuses the walker, so `-p DIR`, `-pDIR` and `--path=DIR` select the data directory.
- `tests/complete.rs`: +3 integration tests and extra cases in 2 existing ones; 2 of them run through the real bash script.

Decisions:

1. With no id typed, `-s` offers nothing even when the filters alone would match one document (the spec says type + id + filters).
2. An invalid or absent TYPE means ids are not narrowed by type (this matters only for `-d`).
3. `--opt=value` works for every value option.
4. Ids typed in another `-s` option are not excluded; only pieces within the same argument are.
5. The catalog loads only for document ids, `-d` values, language, script and translation values, and `-s` once an id is typed. It does not load for subcommands, flags, TYPE names or file-valued options.

Tests (re-run by the coordinator): `cargo test --locked` 315 passed, 0 failed, 4 ignored (the 4 pass with `--ignored`); +22 over step 6's 293 (the completer has 38 unit tests, `tests/complete.rs` has 17). Clippy 0 warnings; fmt ok.

Real data (read-only; `ff __complete` with `-p` first):

- `export ""` gives `dialog model text vocabulary`.
- `export vocabulary isaenko-1` gives `isaenko-1954`.
- `export vocabulary -l heb ""` gives `biblical chayat-2007 frequency kostenko-2014 rath-1918`; `list vocabulary -lheb ""` gives the same 5 ids.
- `export vocabulary isaenko-1954 -s ""` gives `0 1`; `-s 0,` gives `0,1`.
- `export vocabulary -o ""` gives nothing; `export vocabulary -lheb -s ""` gives nothing (no id typed).
- `edit ""` gives the 4 types.
- Laziness: with `PHRASEFORGE_PATH` pointing at a nonexistent directory, `__complete -- export vocabulary -` and `export ""` still answer (no catalog load).
- The real bash function `_ff` (loaded via `eval "$(ff completions bash)"`, `ff` on PATH, `COMP_WORDS` set by hand, NOT an interactive TAB) returns `isaenko-1954` for `ff export vocabulary isaenko-` and the 4 types for `ff edit ""`.

Unverified:

- PowerShell: `pwsh` is not installed and `ff.ps1` was never run; the Rust tests prove only what `__complete` prints.
- An interactive bash TAB (only `_ff` driven by hand-set `COMP_WORDS`), and bash 5.
- Windows and Termux.
- The four bash-script test cases silently pass and print SKIPPED when bash is missing from PATH.
- The arg ids `doc_type` and `id` are coupled to `cli.rs` and pinned only by tests and the smoke run.

### Step 8 — DONE

`README.md` is rewritten (713 lines). Sections: Mission; Build (with a sample legend: `[stderr]` marks stderr lines, `[exit N]` is shown when the exit code is non-zero); Configuration (data path layers, `--path`/`-p`, `PHRASEFORGE_PATH`, config file lookup with a per-OS table, the `path` and `editor` keys, `FF_CONFIG`, rules, and an Editor subsection with the full resolution order, whitespace splitting without quotes, the array form, and the `.cmd`/`.bat` note marked UNVERIFIED); Tab completion (Bash `eval "$(ff completions bash)"`, why eval, `~/.bashrc`, the `--flag=value` limitation; PowerShell marked NOT YET VERIFIED); Data format (header, sections, vocabulary line and separator rule, model, text, dialog, definition files, CSV format); Commands (shared options table, ergonomics paragraph, `list documents|vocabulary|languages|scripts`, `check`, `export` in all forms, `edit`, `completions`); Exit codes; Known limitations; CI. The "read-only" claims were removed.

Verification (done by the coordinator):

- 50 sample commands were run from the repo root against the built binary, using only `tests/fixtures` and an isolated environment. A mechanical re-run compared the output with the README text: identical, 50 of 50.
- The coordinator re-ran 8 of them independently (export stdout, `-s` unknown id, text export error, no-match, export-all refusals) with identical output.
- Forbidden-name grep of the README: no reference file, directory, tool or skill names. The only name-like hit is the pre-existing fixture id `demo-isaenko`. No absolute or home paths.
- Flag audit: every flag in `--help` of `export`, `edit`, `check` and `list *` is documented, and no documented flag is missing in the code.

Findings carried forward.

(A) `--help` wording defects, to fix in step 8b:

1. `ff edit --help` shows `[DOCUMENT]` as optional, but a missing id is an exit-2 error.
2. `ff export --help` does not say that omitting DOCUMENT means export all and needs `-o DIR/`.
3. The clap conflict usage line for `-d` plus a positional shows `--path <DIR>` as required and `<DOCUMENT>` without brackets (clap usage). Report only, unless the fix is trivial.
4. The clap error for `ff export demo-hsk` does not say that TYPE comes first. Consider a clearer value name or help text.
5. `ff --help` still says "Inspect PhraseForge data files", though the tool exports and edits.
6. `ff completions` `<SHELL>` has no description.
7. The `-p/--path` help text is long and repeated on each subcommand. Not wrong; leave it.
8. The text/dialog export error repeats itself (assumption (o)). Keep it.

(B) Stale lines for the gated constitution update in B5 (these files are NOT edited now):

- `specs/mission.md`: the Value proposition still says export to csv/yaml/json/markdown/html/pdf is future and does not mention `ff edit`. Its claim about replacing the operations of an older tool is not made by the README (there is no import or translate command). Optional non-goal: `ff` does not edit data itself, it only launches an editor.
- `specs/tech-stack.md` (version 3), Key conventions:
  - "CLI shape" lacks `export TYPE [DOCUMENT]`, `edit TYPE DOCUMENT`, `-p` and the shared filters.
  - "Config" lacks the `editor` key and the editor resolution order.
  - "Naming" should name `FF_EDITOR` and the `VISUAL`/`EDITOR` fallbacks.
  - "Tab completion" says "ideally completing values from the loaded data"; this is now implemented for Bash (TYPE names, document ids, language/script/translation codes, section ids).
- `specs/roadmap.md`: `export-formats` loses csv (and gets the retitle); the Now line is removed at B5.

Unverified:

- Config location on Termux and Windows.
- `.cmd`/`.bat` editors.
- PowerShell completion.
- Windows and Termux in general.
- The macOS `~/.config` claim comes from code and unit tests only.
- The "about a second or two" completion time and the "about 157 files" figure were not re-measured.
- "Model parsing and export are verified with fixtures only" is a weakened wording, because the real data has no model file as far as the real-data notes in this spec show.

### Step 8b — DONE

The `--help` wording defects of finding group (A) are fixed. Files: `src/cli.rs` (attributes `mut_arg` on Export and Edit, `override_usage` on Edit, doc comments) and the new `tests/help.rs` (4 tests).

New wording:

- `ff --help` about: `List, check, export to CSV and edit PhraseForge data files`.
- `ff export --help`, DOCUMENT: `Document id (same as --document); leave it out to export ALL documents of the TYPE that match the filters, which needs -o DIR/`. TYPE: `Document type; comes first: ff export TYPE [DOCUMENT]`.
- `ff edit --help`: usage `ff edit [OPTIONS] <vocabulary|text|dialog|model> <DOCUMENT>`; DOCUMENT `Document id (required; same as --document)`; TYPE `Document type; comes first: ff edit TYPE DOCUMENT`.
- `ff completions --help`: `<SHELL>  Shell to print the script for: bash or powershell`.

Limit: the Arguments list of `ff edit --help` still shows `[DOCUMENT]`, because clap derives the brackets from `required`, and setting it would replace the custom missing-id error. The clap error for a missing TYPE is unchanged.

Verified by the coordinator: `cargo test --locked` 319 passed, 0 failed, 4 ignored (the 4 pass with `--ignored`); clippy 0 warnings; fmt ok; `ff check` on the real data directory still gives `157 files, 34 errors, 1704 warnings` (unchanged from phase 1).

## Validation

Validation was done by the coordinator, not by a separate tester pass (the user asked to finish). After every step the coordinator re-ran the full suite: `cargo test --locked`, `cargo test --locked -- --ignored` (the 4 real-data tests), `cargo clippy` and `cargo fmt --check`, plus read-only smoke runs against the real data directory; the per-step counts are in Implementation Notes. Final run (after step 8b): `cargo test --locked` 319 passed, 0 failed, 4 ignored (the 4 pass with `--ignored`); clippy 0 warnings; fmt ok; `ff check` on the real data directory `157 files, 34 errors, 1704 warnings`, the same as before this feature. No regression and no pre-existing failure was observed.

Coverage gaps (UNVERIFIED, never run):

- Windows and Termux, including the Android build.
- The PowerShell script and PowerShell completion (`pwsh` is not installed).
- Interactive bash TAB (only the `_ff` function driven with hand-set `COMP_WORDS`) and bash 5.
- Editors that exist only as `.cmd` or `.bat` on Windows.
- CI has never run (there is no remote).
- The macOS `~/.config` claim comes from code and unit tests only.

## Documentation Review

Done in step 8: the README was audited against the code and the `--help` output (50 sample commands re-run and compared, flag audit in both directions). The findings are recorded in the Step 8 notes: group (A) `--help` wording, fixed in step 8b; group (B) stale constitution lines (`specs/mission.md`, `specs/tech-stack.md`, `specs/roadmap.md`), proposed below and not applied.

CI review: {`.github/workflows/ci.yml`, needs change: no, reason: it builds and tests only; it creates no tag or release and runs no changelog step, and this feature adds no build step or dependency}. The workflow has never run (no remote).

## Documentation Updates

- `README.md` rewritten (step 8).
- `CHANGELOG.md` `## [Unreleased]` updated (this closeout): Added and Changed entries for export, edit, the editor config, the shared selection, short options, completion and the README.
- `specs/roadmap.md`: the `## Now` line for this feature removed (B5 bookkeeping).
- `specs/memory.md`: 4 entries appended.
- Constitution updates PROPOSED and pending human approval (not written):
  - `specs/mission.md`: the Value proposition no longer lists export as future work and mentions `ff edit`; optional Non-goals line that `ff` does not edit data itself and only launches the user's editor.
  - `specs/tech-stack.md` Key conventions: CLI shape (`export TYPE [DOCUMENT]`, `edit TYPE DOCUMENT`, `-p`, shared filters); Config (`editor` key and resolution order); Naming (`FF_EDITOR`, `VISUAL`/`EDITOR` fallbacks); Tab completion (implemented for Bash, PowerShell unverified).
  - `specs/roadmap.md`: `export-formats` loses csv and gets a new title.
