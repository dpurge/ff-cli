# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- `ff list documents|vocabulary|languages|scripts`, with `--language`, `--script`, `--translation` and `--document` filters on `documents` and `vocabulary`.
- `ff check` reports problems in `.ff` files as `path:line: error|warning[code]: message`, with a summary line and exit codes 0, 1 and 2.
- Language and Script definition files (plain YAML with the extension `.ff`), used to check the language and script codes in data files.
- Configuration of the data path through `--path`, `PHRASEFORGE_PATH` and `path = [...]` in `config.toml` (`FF_CONFIG` selects the config file).
- Tab completion for Bash through `ff completions bash` (the PowerShell script exists but is not verified).
- CalVer version `2026.12.0` (`YYYY.M.PATCH`), shown by `ff --version`.
- A draft GitHub Actions workflow for Linux, Windows and an Android cross-build; it has not run yet.
- `ff export TYPE [DOCUMENT]` writes `vocabulary` and `model` documents as tab-separated CSV: to stdout, to `-o FILE` or to `-o DIR/`; without DOCUMENT it exports all matching documents with `-o DIR/`; `--force` overwrites existing files; `-s/--section` selects sections. With several matches the first wins, and a stderr line names what is exported.
- `ff edit TYPE DOCUMENT` opens a document in your editor. The editor comes from `--editor`, `FF_EDITOR`, the `editor` key in `config.toml`, `VISUAL` or `EDITOR`, in that order.
- `-s/--section` on `ff list vocabulary`.
- Short options `-p` (`--path`), `-l` (`--language`), `-t` (`--translation`) and `-d` (`--document`).
- Tab completion of TYPE names, document ids, language, script and translation codes, and section ids.
- `README.md` rewritten: mission, configuration, completion setup, data formats and every command.

### Changed

- `ff check` and `ff list` accept the shared selection (a document id plus filters); `ff check` with a selection prints `M of N files` in its summary.
- Every command takes the document id as a positional DOCUMENT argument (`-d/--document` still works).
