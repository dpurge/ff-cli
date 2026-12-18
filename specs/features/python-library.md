---
title: Python and Rust library with validated .ff writer
kind: feature
status: done
version: 1
updated: 2026-12-18
branch: main
---

## Problem / Motivation

The owner wants to script against the PhraseForge data: call LLM models to translate, and assemble documents (epub, pdf, anki). Today the data is reachable only through the `ff` binary (list, check, export CSV/YAML/JSON of some types). There is no library API usable from Python or from another Rust program, and no way to create or modify `.ff` files programmatically: the code has a parser and a model (each parsed item carries 1-based line numbers) but no serializer. The root crate's lib mixes the data library with CLI code (clap, RunError, exit codes, editor, completion), so a Rust user importing it would pull in the CLI.

Assumptions recorded from the user's answers:

- PyO3 binding of the Rust lib (one parser/validator shared with `ff check`).
- Canonical rewrite on save: comments and blank lines in bodies are not preserved; save warns when `//` comments would be dropped.
- All five types (vocabulary, model, text, dialog, inflection) are read and write, delivered as separate slices.
- Plain mutable Python dataclasses; validation on save/write and an explicit `check()`, not on every assignment.
- The user wants the library importable from both Python and Rust.

Sample of the intended Python use (a sketch, not final names):

```python
import ff
lib = ff.open()                      # data path: explicit paths, else PHRASEFORGE_PATH / config as in `ff`
doc = lib.vocabulary("chayat-2007", language="heb", translation="pol")
for section in doc.sections:
    for e in section.entries:        # phrase, grammar, transcription, translations, notes
        e.translations = my_llm_translate(e.phrase)
doc.save()                           # validates first; raises ff.ValidationError (with diagnostics) if invalid
new = ff.Vocabulary("my-doc", data=("deu","latn"), translation=("pol","latn"))
new.add_section("lesson-1").add(phrase="der Hund", grammar="n m", translations=["pies"])
new.write("dat/deu-latn/my-doc.ff", catalog=lib)
```

Rust equivalent: `ff_core::Catalog::load(&paths)`, select a document, edit the model, `ff_core::write::...` returns the validated text or the diagnostics.

## Acceptance Criteria

1. Workspace split with no behaviour change: `crates/ff-core`, `crates/ff-cli`, `crates/ff-py`; `ff-core` has no dependency on `clap`; every existing test passes with the same counts; the binary is still `ff`; README build instructions updated.
2. Rust API: `ff-core` exposes the model, `Catalog::load`, selection by type/language/translation/document id, and a writer that serializes any of the five document types to `.ff` text in one canonical layout, plus a validator that returns the same `Diagnostic`s as `ff check` for the same content.
3. Guaranteed valid: the writer refuses to produce output when validation finds errors (warnings are returned). With a catalog it checks language/script codes against definitions and grammar tags against the data language's grammar file; without a catalog it checks structure only and says so. Post-condition: the produced text is re-parsed and must equal the input model (ignoring line numbers).
4. Round trip: for every fixture and for the real data files available in tests, parse -> write -> parse gives an equal model (comments excluded); writing is idempotent (write(parse(write(x))) == write(x)).
5. Python package `ff` (built with maturin, importable after `maturin develop`/`uv`): `ff.open(paths=None)`; lookup by document type, language, translation and document id (documents are identified by document id + type + data language/script + translation language/script, since ids are not unique; an ambiguous lookup raises an error listing the candidates with their paths); sections and entries as mutable dataclasses; `doc.check()` returning diagnostics; `doc.save()` and `doc.write(path, catalog=...)` raising `ff.ValidationError` on errors; creation of new documents of all five types from scratch.
6. Python and Rust expose the same capabilities; the Python layer contains no parsing or validation rules (a grep of `ff-py` finds no format logic).
7. Tests are offline and fast: Rust unit and round-trip tests, plus Python tests run with pytest through `uv`, using fixtures only (no network, no LLM calls).
8. The CLI behaviour, exit codes and output of `ff` are unchanged (existing integration tests are the proof).
9. Documentation: README/doc page for the library (Rust and Python), CHANGELOG entry; the tech-stack `### Artifacts` table is added when the layout changes.

## Approach

Memory consulted: python|pyo3|write|serializ|format — 2 hits, none relevant to a writer (the CSV export convention applies to export only)

Chosen design: three crates, as in the tech-stack "Library boundary" bullet (`ff-core`, `ff-cli`, `ff-py`).

- Python objects are plain Python dataclasses defined in the `ff` package. The native boundary is small: `ff-core` model types derive serde Serialize/Deserialize, and `ff-py` exposes a few functions that exchange the model as JSON: `load(paths) -> catalog data`, `validate(document, catalog) -> diagnostics`, `render(document, catalog) -> text`. serde_json is already a dependency; it is unverified that this is fast enough for the largest file, so measure on the real data in slice 3.
- Validation always happens in Rust.
- Constructed documents have no line numbers: the model must allow items without a line (decide in slice 2, for example `Option<u32>` or a separate builder). This changes a public type, so keep the change mechanical.
- Format rules: the existing parsers and `doc/*.md` are the source of the format. For dialog and text (and any format question) the PhraseForge skills `phraseforge-core` and `phraseforge-format` win over my reading of the data, and a mismatch is reported, not silently chosen. Their rules go into each slice's brief; tool files of the skills are not named in specs, code or comments.
- Cross-platform: only `std::path`, no POSIX-only APIs; Python code is platform-neutral. Termux/Android Python wheels are not verified and out of scope.

Ordered plan (each slice ends with something the user can run; the user approves each before the next):

1. Workspace split, no behaviour change; add the `### Artifacts` table and `Built from` note to tech-stack.
2. Vocabulary in `ff-core`: serde on the model, writer, validator, round-trip tests, Rust example.
3. `ff-py` with vocabulary: `ff.open`, read, edit, save, create, write, `ValidationError`, pytest via uv, measure the JSON boundary cost.
4. Model, then text, then dialog, then inflection, each as Rust writer + validator + Python class + tests.
5. Docs and packaging instructions (`uv`, `maturin develop`).

Alternatives considered:

- Pure-Python reimplementation: a second parser that can drift from `ff check`.
- Wrapper over the `ff` CLI with JSON: every call spawns a process; writing and validation still need new code.
- pyclass objects with Rust-side setters: validates every assignment and is heavier; the user chose plain dataclasses.

Risks:

- The `ff` name on PyPI / pip distribution name is unverified (module name `ff`, distribution name to be decided).
- pyo3 and maturin versions are unverified until installed (maturin is not installed).
- Canonical rewrite changes the layout of existing hand-edited files and drops `//` comments (save warns).
- Making `Located`/line fields optional touches many parsers.
- The workspace move changes paths in the CI draft workflow (`.github/workflows/ci.yml`, never run).

Testing strategy: offline and fast, fixtures in `tests/fixtures`; the existing suite is the regression baseline for slice 1.

## Affected Areas

- Root `Cargo.toml`, `Cargo.lock`.
- `src/**` (moved to `crates/ff-core/src` and `crates/ff-cli/src`).
- `tests/**` (CLI tests and their fixtures move to `crates/ff-cli/tests`; fixtures are not shared at the root, see Implementation Notes).
- New `crates/ff-core/src/write*` and `validate*`.
- New `crates/ff-py/**` (Cargo.toml, pyproject.toml, `python/ff/`, Python tests).
- `.github/workflows/ci.yml`.
- `README.md`, `doc/` (library page), `CHANGELOG.md`.
- `specs/tech-stack.md` (Artifacts table).
- `.gitignore` (Python build artifacts).

## Out of Scope

- Comment and blank-line preservation on rewrite.
- Android/Termux Python wheels.
- Publishing to PyPI or crates.io.
- The epub/pdf/anki assembly and the LLM translation scripts themselves (the library only supplies and writes data).
- New CLI commands (for example an `ff` command that writes files).
- Changing the `.ff` formats.
- Remote data sources.
- Async API.
- Validation on every attribute assignment.

## Implementation Notes

Slice 1 (workspace split, no behaviour change): done. Work is on `main`, uncommitted (the user commits manually).

- Layout: root `Cargo.toml` is now a workspace (members `crates/ff-core`, `crates/ff-cli`, resolver 3, shared `version`/`edition`/serde dependencies); `crates/ff-core` (lib `ff_core`: catalog, codes, csv, diag, discover, grammar, inflection_check, model, parse/, select) has deps serde and serde_norway only, no clap; `crates/ff-cli` (lib `ff_cli`, bin `ff`: cli, cmd/, config, editor, exit_status, inflection_export, output, `RunError`/`run` in lib.rs) depends on ff-core, clap, serde, serde_json, serde_norway, toml. `src/` moved to the two crates, `tests/` (with the fixtures) moved to `crates/ff-cli/tests/`. Files were moved with plain `mv`, nothing staged.
- Deviation from the Affected Areas text: fixtures stay with the CLI tests in `crates/ff-cli/tests/fixtures` (not shared at the root) because the tests use paths relative to the package directory (163 occurrences of `fixtures/` in `crates/ff-cli/tests/*.rs`); `ff-core` tests in later slices reference them through `../ff-cli/tests/fixtures`. README and `doc/` sample paths were rewritten to `crates/ff-cli/tests/fixtures/...` and the README Build section got one sentence about the workspace.
- Clap removed from the core: `DocType` lost its `clap::ValueEnum` derive; `Selection` and `SectionArgs` in `ff-core/src/select.rs` are plain structs. The CLI defines the clap mirrors in `crates/ff-cli/src/cli.rs`: `DocTypeArg` (ValueEnum), `SelectionOptions`, `SectionOptions` (same field names, short/long flags, help text), each with a `From` into the core type; `run()` in `crates/ff-cli/src/lib.rs` converts. `crates/ff-cli/src/cmd/complete.rs` parses the typed document type through `DocTypeArg`.
- `crates/ff-cli/src/lib.rs` re-exports the core modules (`pub use ff_core::{catalog, codes, csv, diag, discover, grammar, inflection_check, model, parse, select}`) so `crate::model::...` paths in the CLI modules and `ff_cli::...` paths are unchanged. `inflection_export` and `output` stay in `ff-cli` because they use `RunError` and `ExportFormat`.
- No CHANGELOG entry: internal refactor, no user-facing change.
- Not done in this slice: `crates/ff-py` does not exist yet (slice 3); the `.github/workflows/ci.yml` paths were not updated or run.

Slice 2 (vocabulary writer and validator in `ff-core`): done. Work is on `main`, uncommitted.

- New `crates/ff-core/src/write.rs` (public module `ff_core::write`): `render_vocabulary(target, header, sections, catalog: Option<&Catalog>, ending) -> Result<Rendered, WriteError>`, `write_vocabulary_file(target, header, sections, catalog, ending, overwrite) -> Result<Vec<Diagnostic>, WriteError>`, `LineEnding {Lf, CrLf}` with `detect`, `Rendered {text, warnings}`, `WriteError {Invalid{diagnostics}, Exists, Io}`.
- Canonical layout: YAML header (serde_norway), one blank line, then each section as `=== id ===` and its lines `phrase {grammar} [transcription] = tr1; tr2 (note1; note2)` (the ` = ` part is left out when there are neither translations nor notes); LF by default, CRLF on request.
- Guarantee (acceptance criterion 3): the text is parsed back with the same parser as `ff check`; the writer refuses (returns `Invalid` with all diagnostics, nothing written) when the parse gives an error, when the read-back header, section ids, entry count or any entry field (phrase, grammar, transcription, translations, notes) differ from the input (error code `not-representable`, with the written line and what it reads back as), or when the code and grammar checks of `ff check` give an error. Those checks (`codes::code_diagnostics`) run on a catalog made of the given catalog's languages, scripts and grammars plus the document itself; diagnostics about other files are dropped. Without a catalog the result carries the two `no-definition-files` warnings, which is how it says only the structure was checked. Warnings (for example `vocab-no-translation`) are returned with line numbers of the rendered text. Rules not in `ff check` were not added: an empty phrase or an empty section id is accepted, as `ff check` accepts them.
- File writing: without `overwrite` the file is created with create-new and an existing file is `WriteError::Exists`; with `overwrite` the text goes to `<target>.tmp` and is renamed over the target (`std::fs::rename`; its Windows behaviour is documented to replace an existing file but was not run on Windows). The directory of the target must exist.
- Model changes (public types): `Section.line`, `VocabularyEntry.line` and `ModelEntry.line` are now `Option<u32>` (`None` for items not read from a file); parsers set `Some(n)`; `Header`, `LangScript` and `DocType` also derive `Serialize` (`description` and `translation` skipped when `None`). Serde derives on the body types were not added: the JSON boundary is slice 3, where they are needed.
- `LineEnding` is an addition beyond the written Approach: `*.ff` files are `-text` in `.gitattributes` and most existing files use CRLF, so a rewrite that always wrote LF would flip the line endings of whole files.
- New example `crates/ff-core/examples/vocabulary.rs` (`new DATA_DIR OUT.ff`, `rewrite DATA_DIR DOCUMENT_ID OUT.ff`); it is the non-test call site of the new API: `render_vocabulary` is reached through `write_vocabulary_file` (example line ~109), `LineEnding::detect` (line ~98). The library API itself has no production caller yet: the Python binding in slice 3 is its consumer.
- Files: `crates/ff-core/src/write.rs`, `crates/ff-core/src/lib.rs` (`pub mod write`), `crates/ff-core/src/model.rs`, `crates/ff-core/src/codes.rs` (tag diagnostic takes `Option<u32>`), `crates/ff-core/src/parse/vocabulary.rs`, tests `crates/ff-core/tests/write_vocabulary.rs`, example above; test constants patched in `csv.rs`, `parse/header.rs`, `crates/ff-cli/src/cmd/list.rs`.
- Not done in this slice, by plan: README/`doc/` page for the library and the CHANGELOG entry (slice 5); model/text/dialog/inflection writers (slice 4).

Slice 3 (`ff-py` with vocabulary): done. Work is on `main`, uncommitted.

- New crate `crates/ff-py` (lib `_native`, cdylib, package `phraseforge-ff` built with maturin 1.16.0, module name `ff._native`, python-source `python`), deps `ff-core`, `pyo3` 0.30.1 (declarative `#[pymodule] mod _native`, `#[pyclass] Catalog`, `#[pyfunction] line_ending`; both confirmed by compiling and running against the installed pyo3 0.30.1 source), serde, serde_json. The workspace lists it as a member but `default-members` leaves it out, so `cargo build`/`cargo test`/the CI workflow need no Python.
- Native boundary (`crates/ff-py/src/lib.rs`): `Catalog(paths)` with `documents()`, `find(doc_type, document, language, translation, script)` (uses `ff_core::select::Selection::matches`), `vocabulary(index)`, `render_vocabulary(target, document_json, ending)`, `write_vocabulary(target, document_json, ending, overwrite)`; plus `line_ending(path)`. Documents and diagnostics cross as JSON text; results are `{ok, kind, message, text, diagnostics}`. All validation and writing call `ff_core::write`. For this, `VocabularyEntry` and `Section<T>` in `ff-core` now derive `Serialize`/`Deserialize` (`line` has `#[serde(default)]`); no other body type does yet.
- Python package `crates/ff-py/python/ff/`: `errors.py` (`Diagnostic` with `str()` = the `ff check` line, `ValidationError(.diagnostics, .errors)`, `NoDataPathError`, `DocumentNotFoundError`, `AmbiguousDocumentError(.paths)`), `vocabulary.py` (mutable dataclasses `LangScript` (frozen), `Entry`, `Section.add(...)`, `Vocabulary` with `add_section`, `check()`, `save()`, `write(path, library, overwrite=, line_ending=)`), `library.py` (`Library`, `DocumentInfo.load()`, `open(paths=None)`, `Library.documents(type, document=, language=, translation=, script=)`, `Library.vocabulary(...)`), `__init__.py` exports. `check()` returns the diagnostics and never raises; `save()`/`write()` raise `ValidationError` (nothing written), `FileExistsError` or `OSError`; `save()` keeps the file's line ending (detected by `ff_core::write::LineEnding::detect` through `line_ending`); `write()` sets the document's `path`. A document without a library is checked against an empty one (structure only, with the `no-definition-files` warnings).
- Deviations from the spec to flag: (1) `ff.open()` without paths reads only `PHRASEFORGE_PATH`; the `config.toml` of `ff` is not read because that code is tied to the CLI's `RunError` and editor settings and stays in `ff-cli`; moving the data-path part of the config into `ff-core` is not done. (2) `requires-python = ">=3.12"` because 3.12 is the only version tested; (3) the distribution name `phraseforge-ff` is a placeholder, not checked against PyPI (module name is `ff`); (4) `Vocabulary` is the only document class; `DocumentInfo.load()` of other types raises `ValueError` until slice 4; (5) a library-wide `check()` (all files, like `ff check`) was not added.
- Added to `.gitignore`: `.venv/`, `__pycache__/`, `*.so`, `*.pyd`, `*.egg-info/`, `.pytest_cache/`. The dev environment is a local venv at `crates/ff-py/.venv` (created with `uv venv`, `uv pip install maturin pytest`, then `maturin develop`).

Slice 4 (model, text, dialog, inflection: all five document types read and write): done. Work is on `main`, uncommitted.

- `crates/ff-core/src/model.rs`: `line` is `Option<u32>` on every body type (`Located`, `TextSection`, `Turn`, `DialogSection`, `Lemma`, `TagBlock`, `Form`, `InflectionEntry`, plus the earlier `Section`, `VocabularyEntry`, `ModelEntry`), with `#[serde(default)]`; all body types derive Serialize/Deserialize (`DialogItem` is internally tagged with `kind` = `turn`|`narration`); `Body::doc_type()`, `Body::sections_to_json()` and `Body::sections_from_json(doc_type, value)` were added. Parsers and `inflection_check.rs` were adapted. `ff-core` now depends on `serde_json`.
- `crates/ff-core/src/write.rs` is generalized: `render(target, header, body, catalog, ending)` and `write_file(target, header, body, catalog, ending, overwrite)` replace the vocabulary-only functions (`render_vocabulary` and `write_vocabulary_file` no longer exist; the slice 2 and 3 notes above name them as they were then). Canonical layouts: vocabulary and model lines `phrase {grammar} [transcription] = tr1; tr2 (notes)` (model without grammar); text: `# title`, then lines; dialog: `@Name:` or `--:` turns with two-space-indented lines, a blank line between paragraphs, narration lines unindented; inflection: lemma line, then forms, with a `##` line written whenever a form's `block_tags` differ from the previous form's (bare `##` for none). The `blocks` of an inflection entry are ignored when writing (derived from the forms; a block with no form is dropped). The read-back guarantee compares the JSON of the sections without line numbers (`not-representable` errors name the section or entry and what it reads back as).
- Format source: the existing parsers and `doc/`. The PhraseForge skills agree with them for vocabulary and model lines, dialog turns (`@Name:`, `--:`, indented body, narration) and `# title`; the skills do not define inflection tables, so `doc/inflection-tables.md` and the parser are the source there. No disagreement between a skill and the parser was found.
- `crates/ff-py`: the native layer is generalized to `Catalog.document(index)`, `render(target, doc_json, ending)` and `write(target, doc_json, ending, overwrite)` (all types). Python: `document.py` (`Document` base with `check/save/write`, `LangScript`), `vocabulary.py`, `model.py` (`Model`, `ModelSection`, `ModelEntry`), `text.py` (`Text`, `TextSection`), `dialog.py` (`Dialog`, `DialogSection`, `Turn`, `Narration`), `inflection.py` (`Inflection`, `InflectionEntry`, `Lemma`, `Form` with `block`); `Library.document(type, id, ...)` plus `.vocabulary/.model/.text/.dialog/.inflection`; `DocumentInfo.load()` works for every type (this replaces deviation (4) of slice 3).
- The example is now `crates/ff-core/examples/rewrite.rs` (`DATA_DIR TYPE DOCUMENT_ID OUT.ff`, any type; keeps the original line ending); `examples/vocabulary.rs` was removed.
- Not changed: an empty phrase or an empty section id is accepted, as `ff check` accepts them.

Slice 5 (documentation): done. Work is on `main`, uncommitted.

- New `doc/library.md`: what the library is, install steps for Python (`uv venv`, `uv pip install ./crates/ff-py`; development install with `maturin develop`) and Rust (path dependency on `crates/ff-core`), opening data, finding documents, write/save/check semantics, canonical rewrite caveats, line endings, one tested sample per document type (vocabulary, model, text, dialog, inflection) in Python and in Rust, a sample of checking against definitions, the `rewrite` example, and limits.
- The samples are tested: `crates/ff-core/src/lib.rs` has a `#[cfg(doctest)]` item that `include_str!`s `doc/library.md`, so `cargo test` compiles and runs its 6 Rust blocks as doctests; `crates/ff-py/tests/test_docs.py` runs the `python` blocks in order in an empty directory. Blocks marked `py` (the lookup overview) are illustrative and not run.
- `README.md`: new section "Library for Rust and Python" (install, snippet, link), a bullet in the Data formats list, a line in "What ff is not", two lines in Known limitations. `CHANGELOG.md` `## [Unreleased]` / `### Added`: three entries. `.gitignore` was done in slice 3.

## Validation

Slice 1 (workspace split):

- Baseline before any change (`cargo test`): 434 passed, 0 failed, 4 ignored, 22 test binaries (189 unit tests in the root lib).
- After the split (`cargo test --locked`): 434 passed, 0 failed, 4 ignored, 24 test binaries (the 189 unit tests are now 79 in ff-cli and 110 in ff-core). The 4 ignored tests are the same as in the baseline; all four are marked `#[ignore = "needs the real data directory"]` (`crates/ff-cli/tests/list_documents.rs:241` and `:251`, `crates/ff-cli/tests/list_vocabulary.rs:193`, `crates/ff-cli/tests/check.rs:343`), and this slice does not change them.
- `cargo build --release --locked` ok, `ff --version` prints `ff 2026.12.0`; `cargo clippy --workspace --all-targets` no warnings; `cargo build -p ff-core` ok; `cargo tree -p ff-core --edges normal` contains no clap.
- CLI interface compared against a clean build of the original commit (git worktree): `--help` and `-h` of the root command and of the 13 subcommands (list, list documents|vocabulary|inflections|languages|scripts|grammar, describe, describe grammar, check, export, edit, completions), `ff completions bash|powershell`, `--version`, 9 usage-error invocations (with exit codes), 18 `__complete` candidate lists against the fixture data, and 7 data commands (list documents|vocabulary|languages|scripts|inflections, check, export): all outputs and exit codes identical (0 differences).
- Not verified: the Android cross-build and the GitHub Actions workflow (never ran); README samples were spot-checked (list scripts, list documents, check on `bad`), not all re-run.
- Call sites (grep): `DocTypeArg` in cli.rs (args of export/edit) and cmd/complete.rs; `SelectionOptions`/`SectionOptions` in cli.rs and converted in lib.rs `run()`; core re-exports used by every CLI module.

Slice 2 (vocabulary writer and validator):

- `cargo test --workspace --locked`: 446 passed, 0 failed, 5 ignored, 25 test binaries (slice 1: 434 passed, 4 ignored). New: 8 unit tests in `write.rs` (canonical layout exactly, notes without translations, idempotence, CRLF, refused entries, unbalanced brackets/duplicate sections/bad section ids, wrong header type, header-only document) and 3 integration tests in `crates/ff-core/tests/write_vocabulary.rs` (diagnostics of an invalid document equal the `ff check` diagnostics for the same file: undefined language, two tag errors, line without translation; a valid document is written and `ff check` reports exactly the warnings the writer returned; create/refuse-overwrite/replace file behaviour with no leftover `.tmp`), plus 1 round-trip test over the valid fixture vocabulary documents (needs at least 2 round-tripped) and 1 ignored real-data round-trip test (`every_valid_real_vocabulary_round_trips`, ignored: needs the real data directory, same convention as the existing ignored tests; it was NOT run because that directory does not exist on this machine).
- The 5 ignored tests all say `needs the real data directory`.
- `cargo clippy --workspace --all-targets`: no warnings. `cargo tree -p ff-core --edges normal`: only serde and its derive/serde_norway side; no clap.
- Ran the example by hand in a scratch directory: `new` wrote a valid file and a second run was refused (`already exists`); with definitions lacking `deu` it refused with `error[undefined-language]`; `rewrite` of the Hebrew fixture kept CRLF and differed from the original only by the blank lines between sections.
- Not verified: Windows behaviour of the temporary-file rename; the real-data round trip; slice 1's CLI comparison was not repeated (no CLI source changed except one test constant and the `Option<u32>` line of a tag diagnostic; the CLI integration tests in the suite pass).

Slice 3 (`ff-py` with vocabulary):

- `crates/ff-py/.venv/bin/python -m pytest -q` in `crates/ff-py`: 13 passed, 0 failed, 0 skipped. Tests are in `crates/ff-py/tests/test_vocabulary.py`: lookup by type/language/translation/id, read into sections and entries, ambiguous and unknown id, unknown type, non-vocabulary load, `PHRASEFORGE_PATH` default and its absence, unreadable directory, edit+save keeps CRLF, build from scratch + write + read back + refuse overwrite + CRLF, invalid document raises `ValidationError` with the `ff check` diagnostics and writes nothing, structure-only check without a library, `save()` without path, and a grep-style test that the Python sources contain no format rules (no `"==="`, `.split(";"`, `.split("="`, `import re`).
- `cargo test --locked` (default members): 446 passed, 0 failed, 5 ignored (same as slice 2; the 5 ignored are the real-data tests); `cargo build --workspace` builds `ff-py`; `cargo clippy --workspace --all-targets`: no warnings.
- Release wheel (`maturin build --release`) installed into a fresh venv with `uv pip install` imports as `ff` and lists the fixture documents with `PHRASEFORGE_PATH` set (run with `python -I` from outside the repo).
- JSON boundary cost, measured on a synthetic vocabulary of 50,000 entries (2.1 MB file; 100 sections x 500 entries, with transcription, two translations and a note): write 0.47 s, open 0.18 s, load 0.36 s, save 0.52 s, check 0.55 s. Real data is not available on this machine, so the real largest file was not measured.
- Not verified: Python versions other than 3.12; Windows and Termux/Android; PyPI name; the real data directory.

Slice 4 (all five document types), commands re-run on 2026-12-18:

- `cargo test --locked` (default members): 457 passed, 0 failed, 5 ignored (all `needs the real data directory`), 25 test binaries, which includes the 6 doctests of `doc/library.md`. `crates/ff-py` `.venv/bin/python -m pytest -q`: 29 passed, 0 failed (13 in test_vocabulary.py, 14 in test_documents.py, 2 in test_docs.py).
- Also run when slices 4 and 5 were finished: `cargo clippy --workspace --all-targets` 0 warnings; `cargo build --release --locked` ok; `cargo doc -p ff-core --no-deps` ok.
- The Python samples of the guide were run in an empty directory and `ff check -p data` on the files they wrote gave `8 files, 0 errors, 0 warnings`, exit 0 (files of all five types written by the library are accepted by `ff check`); the invalid sample document was refused and not written, with `undefined-language` and `tag-unknown-value`.
- CLI interface compared against a clean build of the original commit (git worktree): 14 invocations (`check` on data+defs, bad, export, defs-bad/within; `list documents|vocabulary|inflections|grammar|languages`; `export vocabulary|model|inflection --format yaml|json`) gave identical output and exit codes.
- Fixture round trip: every valid fixture document of all five types reads back equal and rewriting changes nothing (test `every_valid_fixture_document_of_every_type_round_trips`). The real-data round trip (`every_valid_real_document_round_trips`, ignored) was NOT run: the real data directory does not exist on this machine. Install paths checked: `uv pip install <repo>/crates/ff-py` into a fresh venv (about 6 s) and a scratch Rust project depending on `ff-core` by path.
- Not verified: Windows, Termux/Android, Python other than 3.12, the CI workflow (never ran), a git dependency on the repository, the real data.

Slice 5 (documentation): the checks are those of slice 4 above; the doc samples are run by `cargo test` (6 doctests) and by `test_docs.py` (2 tests).

## Documentation Review

Changelog: root `CHANGELOG.md` is the only changelog (all artifacts share it per tech-stack). `{path: CHANGELOG.md, category: Added, entry: library for Rust and Python (three entries: the library, the validated writer, the `rewrite` example)}`. Internal refactors (workspace split, optional `line`) need no entry.

Docs checked:

- `{file: README.md, needs change: yes (done), reason: library section, data formats bullet, "What ff is not", known limitations}`
- `{file: doc/library.md, needs change: yes (new file), reason: install, usage and one tested sample per document type}`
- `{file: doc/ff-container.md, needs change: no, reason: still true}`
- `{file: doc/document-bodies.md, needs change: no, reason: still true, the writer follows it; fixture paths fixed in slice 1}`
- `{file: doc/inflection-tables.md, needs change: no, reason: still true, the writer follows it}`
- `{file: doc/definition-files.md, needs change: no, reason: fixture paths fixed in slice 1}`

Constitution:

- `specs/tech-stack.md`: drift found in the Library boundary bullet (it said the writers for the other types were planned); fixed (version 8).
- `specs/mission.md`: DRIFT found, NOT applied. It describes only the `ff` binary and lists users as working "from a terminal"; the library (Rust and Python, to script LLM translation and assemble documents) is now a use of the data. PROPOSED, needs the user's approval through the constitution update gate: add to Value proposition a sentence such as "The same data library is usable from Rust and Python, so scripts can read, translate and write the data." and in Users "and scripts of the same person".
- `specs/roadmap.md`: the `## Now` line of this feature removed.

CI review: `{file: .github/workflows/ci.yml, needs change: no, reason: it runs `cargo test --locked` and `cargo build --release --locked` at the workspace root, which use `default-members` (ff-core, ff-cli), so no Python is needed; `cargo test` now also runs the 6 doctests of `doc/library.md`; the Android cross-build builds the same default members}`. The Python tests are not in CI: a Python/maturin job in a workflow that has never run could not be verified locally, so none was added (a follow-up if the workflow is activated). `.github/workflows/` holds only `ci.yml`; it creates no tag, so there is no release-wiring finding.


## Documentation Updates

- `README.md`: section "Library for Rust and Python" and related lines (see slice 5 in Implementation Notes).
- `CHANGELOG.md`: three entries under `## [Unreleased]` / `### Added`.
- `doc/library.md`: new library guide with tested samples.
- `.gitignore`: Python build artifacts (slice 3).
- Constitution: `specs/tech-stack.md` updated to version 8 (Library boundary bullet now says the writers and validators exist for all five types), see that file. `specs/roadmap.md`: `## Now` line removed (no version bump). `specs/mission.md`: proposal pending the user's approval (see Documentation Review); not applied.
