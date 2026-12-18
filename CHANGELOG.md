# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Library for Rust (`ff-core`) and Python (the package `ff`, built from `crates/ff-py`): read the five document types by type, language, translation and id, edit them as plain objects, and create `.ff` files programmatically. A file is only written when `ff check` would accept it; see `doc/library.md` for the install steps and a code sample for each document type.
- `.ff` writer in `ff-core` (`ff_core::write`): one canonical layout, LF or CRLF, no overwrite unless asked, replacement through a temporary file.
- Example `cargo run -p ff-core --example rewrite` shows what a canonical rewrite changes in a document.
- `ff list documents|vocabulary|languages|scripts`, with `--language`, `--script`, `--translation` and `--document` filters on `documents` and `vocabulary`.
- `ff check` reports problems in `.ff` files as `path:line: error|warning[code]: message`, with a summary line and exit code 1 when it finds errors (see "Exit codes" in the README).
- Language and Script definition files (plain YAML with the extension `.ff`), used to check the language and script codes in data files.
- Configuration of the data path through `--path`, `PHRASEFORGE_PATH` and `path = [...]` in `config.toml` (`FF_CONFIG` selects the config file).
- Tab completion for Bash through `ff completions bash` (the PowerShell script exists but is not verified).
- CalVer version `2026.12.0` (`YYYY.M.PATCH`), shown by `ff --version`.
- A draft GitHub Actions workflow for Linux, Windows and an Android cross-build; it has not run yet.
- `ff export TYPE [DOCUMENT]` writes `vocabulary` and `model` documents as tab-separated CSV: to stdout, to `-o FILE` or to `-o DIR/`; without DOCUMENT it exports all matching documents with `-o DIR/`; `--force` overwrites existing files; `-s/--section` selects sections. With several matches the first wins, and a stderr line names what is exported.
- `ff edit TYPE DOCUMENT` opens a document in your editor. The editor comes from `--editor`, `FF_EDITOR`, the `editor` key in `config.toml`, `VISUAL` or `EDITOR`, in that order.
- `-s/--section` on `ff list vocabulary`.
- Short options `-p` (`--path`), `-l` (`--language`), `-t` (`--translation`) and `-d` (`--document`).
- Tab completion of TYPE names, document ids, language, script and translation codes, section ids (also the entry ids of inflection documents) and the values of `--format`.
- `README.md` rewritten: mission, configuration, completion setup and every command, with links to the pages of `doc/` that describe the file formats.
- `//` comment lines in the bodies of vocabulary and model files.
- Grammar definition files (`type: grammar`) with checks, described in `doc/grammar-definition.md`.
- `ff list grammar -l LANG` shows the classes and categories of a language.
- `ff describe grammar -l LANG [TAG...]` shows names, descriptions and tests as markdown.
- `ff check` validates the grammar tags of vocabulary lines against the grammar definition of the data language (languages without a grammar file are not checked); see `doc/grammar-tags.md`.
- Document type `inflection` (inflection tables, several words per file), checked by `ff check`; see `doc/inflection-tables.md`.
- `ff list inflections` shows one line per inflection entry.
- `ff export inflection --format yaml|json` writes inflection tables with the full tag and the resolved category values of every form; see `doc/export-formats.md`.

### Changed

- `ff check` and `ff list` accept the shared selection (a document id plus filters); `ff check` with a selection prints `M of N files` in its summary.
- Every command takes the document id as a positional DOCUMENT argument (`-d/--document` still works).
- Exit codes now distinguish kinds of failure (see "Exit codes" in the README): configuration failures exit 3 (was 2) and I/O and output failures exit 4 (was 2).
- An editor that exits non-zero or is killed by a signal makes `ff edit` exit 4, instead of passing the editor's own status through.
