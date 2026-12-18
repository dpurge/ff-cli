# Project Memory

<!-- Append-only, one entry per line: `YYYY-MM-DDTHH:MM:SSZ [tag] text`. See the `memory-format` skill. Do not read this file in full — grep it. -->

2026-12-11T18:06:54Z [gotcha] On macOS bash 3.2, `source <(cmd)` silently defines nothing; use `eval "$(cmd)"` (applies to `ff completions bash`).
2026-12-11T18:06:54Z [gotcha] In zsh an unquoted glob such as `--include=*.ff` in a command fails with "no matches found"; quote it.
2026-12-11T18:06:54Z [build] `cargo test --locked` and `cargo build --release --locked` in CI require Cargo.lock to be committed.
2026-12-11T18:06:54Z [env] With rustc 1.97, `cargo init` picks edition 2024.
2026-12-11T18:06:54Z [domain] `serde_norway::Error::location()` gives the file line of a YAML header error when the header starts on line 1 (src/parse/header.rs).
2026-12-11T19:41:00Z [decision] Accepted: `ff export` and `ff edit` take the document TYPE (vocabulary, text, dialog, model) as a required first positional, with no default, because the same id normally exists in several types, scripts and translations; several matches use the first by path order and a stderr line names the choice (user decision).
2026-12-11T19:41:01Z [decision] Accepted: `ff export TYPE` without DOCUMENT exports all matching documents and requires `-o DIR/` (one `<basename of the .ff>.csv` each); stdout and `-o FILE` are exit 2. Only vocabulary and model export; text and dialog have no CSV format. `ff edit` requires DOCUMENT.
2026-12-11T19:41:02Z [convention] CSV export (src/csv.rs): UTF-8 without BOM, LF, TAB-separated, header Phrase/Grammar/Transcription/Translation/Notes, one `# === <section id> ===` row per section, translations and notes joined with `; `, a TAB inside a field becomes a space, no quoting, model has an empty Grammar. Other export formats must stay consistent.
2026-12-11T19:41:03Z [convention] Editor resolution order for `ff edit` (src/editor.rs): `--editor`, env `FF_EDITOR`, `editor` in config.toml (string or array), env `VISUAL`, env `EDITOR`, else exit 2. Strings split on ASCII whitespace without quotes; the document path is appended last; `ff edit` never jumps to a section or line.
2026-12-14T12:00:00Z [gotcha] The specs validator reads `##` lines inside code fences as section headings, so samples with `##` lines in a feature spec must be indented.
2026-12-14T12:00:01Z [convention] Exit codes of `ff`: 0 success, 1 data errors (`ff check`), 2 usage, 3 configuration, 4 other runtime; src/exit_status.rs decides them in one place.
2026-12-14T12:00:02Z [gotcha] Tests that start a real editor program (`true`, `false`, `sh`) must be `#[cfg(unix)]`, because the Windows CI runner may not have those programs.
2026-12-14T12:00:03Z [convention] Grammar tag uniqueness is per language file across classes, categories and values (`grammar-duplicate-tag` in src/parse/grammar.rs), so a category and a value cannot share a tag.
2026-12-14T12:00:04Z [convention] An inflection form's full tag is the lemma tag, then the `##` block tags, then the line tags, validated as one tag in the class's category order (`tag-category-order`), so fixed lemma-level values must come first in the class's category list.
2026-12-18T16:14:58Z [gotcha] `crates/ff-py` is a workspace member but not a default member: build and test it with `maturin develop` and `python -m pytest` inside `crates/ff-py` (local venv `.venv` made with `uv venv`); plain `cargo build` and `cargo test` skip it.
2026-12-18T16:14:58Z [gotcha] `CARGO_TARGET_TMPDIR` exists only for integration tests, not for unit tests or doctests; the samples in `doc/library.md` use `std::env::temp_dir()`.
2026-12-18T16:14:58Z [convention] `doc/library.md` is the single source of the library samples: its `rust` blocks run as doctests of `ff-core` (`crates/ff-core/src/lib.rs`) and its `python` blocks run in `crates/ff-py/tests/test_docs.py`; edit samples there and keep each block self-contained.
2026-12-18T16:14:58Z [decision] Accepted: the writer (`crates/ff-core/src/write.rs`) guarantees validity by reading its own output back with the `ff check` parser and comparing the section JSON without line numbers; rules not in `ff check` (empty phrase, empty section id) are deliberately not added.
