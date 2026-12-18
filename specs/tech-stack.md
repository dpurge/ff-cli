---
version: 8
status: approved
updated: 2026-12-18
---

# Tech stack

## Languages & runtimes

- Rust, developed with rustc and cargo 1.97.1 (installed locally).
- Target platforms: Windows, Linux, and Android (the binary runs in Termux).
- Config format: TOML.
- Data format: `.ff` files (YAML header, then sections separated by `=== chunk-id ===`). Definition files for Language, Script and Grammar (one grammar file per language, `type: grammar`) are plain YAML content with the `.ff` extension. Inflection documents (`type: inflection`) hold several words per file. A whole line that starts with `//` is a comment in vocabulary, model and inflection bodies.
- Python `>=3.12` for the `ff` Python package (3.12 is the version tested).

## Frameworks & libraries

- clap 4.6.x with the derive feature: command-line parsing and the command tree used for tab completion.
- serde 1.0.x with the derive feature: deserializing headers, definition files and the config file.
- serde_norway 0.9.x: YAML headers, definition files and the YAML export of inflection tables. Chosen over a deprecated upstream crate and a less recently released fork; it provides error locations (line numbers) for diagnostics.
- serde_json 1.0.x (MIT OR Apache-2.0): the JSON export of inflection tables.
- toml 1.2.x: the config file; its error spans give the line in config errors.
- pyo3 0.30.1 (declarative module) and maturin 1.16.0 build the `ff-py` extension, a thin Python binding over the Rust library crate; `uv` creates the dev venv. The extension is a member of the workspace but not a default member.

New crates are still verified before use.

## Infrastructure & tooling

- Build and test: `cargo build`, `cargo test`.
- CI: GitHub Actions workflows building for Windows, Linux and Android.
- PDF export: the `typst` CLI, an optional external tool, installed locally.
- CI: `.github/workflows/ci.yml` exists as a draft that has never run: `cargo test` on ubuntu-latest and windows-latest, an Android (aarch64-linux-android) cross-build, and uploaded binaries as artifacts.
- Versioning: CalVer, format `YYYY.M.PATCH` (valid semver for Cargo, for example `2026.12.0`, no zero-padded month). Confirmed by the user.

### Artifacts

| Artifact | Root | Changelog | Versioning |
| --- | --- | --- | --- |
| `ff-cli` (the `ff` binary) | `crates/ff-cli` | `CHANGELOG.md` | lockstep (`Cargo.toml`) |
| `ff-core` | `crates/ff-core` | `CHANGELOG.md` | lockstep (`Cargo.toml`) |
| `phraseforge-ff` (Python package `ff`) | `crates/ff-py` | `CHANGELOG.md` | lockstep (`Cargo.toml`, `crates/ff-py/pyproject.toml`) |

Built from: `ff-cli` and `ff-py` depend on `ff-core` by path; a change under `crates/ff-core` reaches `ff-cli` and `ff-py`, so a user-facing change there needs an entry in the shared `CHANGELOG.md`.

## Key conventions

- Code must be clear and easy to read, with precise data structures for PhraseForge data.
- Cross-platform code: use `std::path` and `Path::is_absolute`. Do not use POSIX-only APIs (mode bits, `O_NOFOLLOW`, `fchmod`, `fcntl`, `termios`, `geteuid`) unless platform-guarded and tested.
- Config: TOML file `config.toml`, located by `FF_CONFIG` if set, else `%APPDATA%\ff\config.toml` on Windows, else `$XDG_CONFIG_HOME/ff/config.toml` or `$HOME/.config/ff/config.toml`. The data path precedence is `--path`, then `PHRASEFORGE_PATH` (shared with other PhraseForge tools; `FF_*` is for settings specific to `ff`), then the `path` list in the config file; the first non-empty layer wins as a whole, and with none configured `ff` fails with exit code 3 instead of using a default. The config file holds `path`, a list of directories searched recursively for PhraseForge data; the environment variable uses the OS path separator.
- Exit codes: 0 success; 1 data errors (`ff check` found errors); 2 wrong usage; 3 configuration errors; 4 other runtime errors (I/O, editor). One place in the code decides the code of every failure.
- CLI shape: subcommands plus filters, for example `ff list vocabulary --language heb --translation pol --document chayat-2007`, `ff list languages|scripts|documents|inflections`, `ff list grammar -l deu`, `ff describe grammar -l deu`, `ff check`, `ff export inflection --format yaml`.
- Tab completion for PowerShell (Windows) and Bash (Linux), ideally completing values from the loaded data.
- Naming: config keys and environment variables are snake_case and `UPPER_SNAKE` (`PHRASEFORGE_` prefix for variables shared across PhraseForge tools, `FF_` for `ff` only). Language codes are ISO 639-3 lowercase and script codes are ISO 15924 lowercase, as used in the data (for example `heb`, `hebr`).
- Grammar tags in vocabulary lines are checked by `ff check` against the grammar definition file of the data language (word classes, categories, values); a language without a grammar file is not checked, and legacy class-less tags are errors.
- Library boundary (`python-library` feature): the repository is a Cargo workspace with `crates/ff-core` (library: model, parsing, catalog, selection, grammar, diagnostics, the `.ff` writers and validators for all five document types) and `crates/ff-cli` (the `ff` binary: CLI, config, editor, completion, exit codes). `crates/ff-py` (the PyO3 binding, built with maturin) exists; it is kept out of the default CLI build so `cargo build` and the Android cross-build need no Python. No `clap` and no CLI types in `ff-core`; all data rules live in `ff-core`, so Python and Rust callers get the same validation as `ff check`. The Python package is named `ff`, the Rust library crate `ff-core`. The Python package reads the data path from explicit paths or `PHRASEFORGE_PATH` only (the config file is not read yet).
- Environment targets: none. The project has no cluster, cloud, registry or database.
