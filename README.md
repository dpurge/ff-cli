# ff

`ff` is a command-line tool for the PhraseForge data files (`.ff`): the vocabulary, text, dialog, model and inflection documents of a personal language-learning data set. It lists them, checks them for problems, exports vocabulary and model documents as tab-separated CSV (for example for flashcards), exports inflection tables as YAML or JSON and opens a document in your own editor, always by document id, from any directory.

It is for one person who keeps such a data set and works in a terminal on Linux, Windows or Android (Termux). Language and script codes are declared in definition files, not built into the tool, so `ff check` can verify that the data is consistent.

What `ff` is not:

- The command does not edit data itself. `ff edit` only starts the editor you configured, and `ff export -o` only writes new files (it never overwrites a file unless you pass `--force`). To read and write the data from your own scripts, use the library for [Rust and Python](#library-for-rust-and-python).
- It exports CSV (vocabulary, model) and YAML or JSON (inflection) only. There are no other export formats, no import, no translation and no merging of data.
- It reads only `.ff` files. Legacy `.txt` files next to the data are ignored.

## Build

```
cargo build --release
```

The repository is a Cargo workspace: `crates/ff-core` is the data library (model, parser, catalog, checks) and `crates/ff-cli` is the `ff` binary built on it. The binary is `target/release/ff`. The version uses CalVer, `YYYY.M.PATCH`:

```
$ ff --version
ff 2026.12.0
```

The samples in this file use the fixtures in this repository. Run them from the repository root with `ff` on your `PATH` (or use `target/release/ff`). In a sample, lines that start with `[stderr]` are what `ff` printed on stderr (they are listed first; a terminal interleaves the two streams), and `[exit N]` is shown when the exit code is not 0. The samples write their files under `.agent/tmp/`, a scratch directory that git ignores; any directory works. They were run with `FF_CONFIG=.agent/tmp/nonexistent.toml` (so no config file) and without `PHRASEFORGE_PATH`, `FF_EDITOR`, `VISUAL` and `EDITOR`; with your own settings, the "no data path" and "no editor" samples differ.

## Library for Rust and Python

The data can be read, changed and created from Rust (`ff-core`) and Python (the package `ff`), with the same parser and checks as `ff check`; a file is only written when it is valid. Install the Python package from a clone of this repository (Python 3.12 or newer, a Rust toolchain and [`uv`](https://docs.astral.sh/uv/)):

```
uv venv .venv && source .venv/bin/activate
uv pip install ./crates/ff-py
```

```python
import ff

library = ff.open(["dat"])
doc = library.vocabulary("chayat-2007", language="heb", translation="pol")
doc.sections[0].entries[0].translations = ["new translation"]
doc.save()
```

(Use the ids and paths of your own data; the samples in `doc/library.md` are complete and tested.) [doc/library.md](doc/library.md) has the install steps for both languages and a tested code sample to read and write each document type (vocabulary, model, text, dialog, inflection).

## Configuration

`ff` searches the configured directories recursively for `.ff` files. Directory symlinks are not followed. The data path comes from the first of these that is not empty (lists are not merged):

1. `--path <DIR>` or `-p <DIR>`, repeatable, valid on every command.
2. `PHRASEFORGE_PATH`, a list of directories separated by the OS path separator (`:` on Linux, macOS and Termux, `;` on Windows). The variable carries the PhraseForge prefix because other PhraseForge tools share it.
3. `path = [...]` in the config file.

If none is set, `ff` fails with exit code 3:

```
$ ff list documents
[stderr] ff: error: no data path configured (use --path, PHRASEFORGE_PATH or the config file)
[exit 3]
```

The same data path from the environment (relative to the current directory):

```
$ PHRASEFORGE_PATH=crates/ff-cli/tests/fixtures/data:crates/ff-cli/tests/fixtures/defs ff list scripts
[stderr] 0 errors, 1 warning; run ff check
CODE  NAME             DOCUMENTS  ENTRIES
hans  Simplified Han   3          6
hant  Traditional Han  2          0
hebr  Hebrew           2          5
latn  Latin            2          0
```

### Config file

The config file is TOML. It is looked up in this order:

1. `FF_CONFIG`, if set (settings specific to `ff` use the `FF_` prefix).
2. Windows: `%APPDATA%\ff\config.toml`.
3. `$XDG_CONFIG_HOME/ff/config.toml`.
4. `$HOME/.config/ff/config.toml`.

| System | Config file |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/ff/config.toml`, else `~/.config/ff/config.toml` |
| macOS | the same as Linux (`~/.config/ff/config.toml`, not `~/Library`) |
| Termux (Android) | the same as Linux, with the Termux `$HOME` (UNVERIFIED: not run on Termux) |
| Windows | `%APPDATA%\ff\config.toml` (UNVERIFIED: not run on Windows) |

The keys are `path` (a list of directories) and `editor` (a string or a list of strings, see below). Example:

```
path = ["data", "defs"]
editor = ["emacsclient", "-n"]
```

Rules:

- A missing config file is fine. An invalid one is an error that names the file and line, and exits 3 (here the file contains only `path = [`):

```
$ FF_CONFIG=.agent/tmp/bad.toml ff list scripts
[stderr] ff: error: .agent/tmp/bad.toml:1: unclosed array, expected `]`
[exit 3]
```

- `path` is read only when `--path` and `PHRASEFORGE_PATH` are both empty; `editor` is read only when `--editor` and `FF_EDITOR` give nothing.
- A bad `editor` value does not break `ff list`, and a bad `path` does not block the editor lookup.
- Relative paths in the config file resolve against the config file's directory. Relative paths from `--path` and `PHRASEFORGE_PATH` resolve against the current directory. For example, with the file `.agent/tmp/path.toml`:

```
path = ["../../crates/ff-cli/tests/fixtures/data", "../../crates/ff-cli/tests/fixtures/defs"]
```

```
$ FF_CONFIG=.agent/tmp/path.toml ff list scripts
[stderr] 0 errors, 1 warning; run ff check
CODE  NAME             DOCUMENTS  ENTRIES
hans  Simplified Han   3          6
hant  Traditional Han  2          0
hebr  Hebrew           2          5
latn  Latin            2          0
```

### Editor

`ff edit` chooses the editor from the first of these that is not empty (an empty or whitespace-only value is skipped):

1. `--editor CMD`
2. the environment variable `FF_EDITOR`
3. the `editor` key in the config file
4. the environment variable `VISUAL`
5. the environment variable `EDITOR`

If none is set, `ff` exits with code 3 and names every place (the config path is the resolved one):

```
$ ff edit vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data
[stderr] ff: error: no editor configured (use --editor, FF_EDITOR, `editor` in .agent/tmp/nonexistent.toml, VISUAL or EDITOR)
[exit 3]
```

How the command is built:

- `--editor`, `FF_EDITOR`, `VISUAL` and `EDITOR` are split on whitespace. There is no quote handling and no shell: `--editor "my editor"` is two words.
- In the config file, `editor` is either a string (split on whitespace the same way) or a list of strings: the program, then its arguments, used as written. Use the list form for a program path that contains spaces, for example `editor = ["my editor", "--wait"]`.
- The document path is appended as the last argument. `ff` waits for the editor. If the editor exits with 0, so does `ff`; if it exits with another status or is killed by a signal, `ff` prints an error and exits 4. A command that returns at once, such as `emacsclient -n`, works.
- If the program cannot be started, `ff` exits 4 and names the program and where it came from (`--editor`, `FF_EDITOR`, the config file, `VISUAL` or `EDITOR`).
- UNVERIFIED (Windows, not tried): an editor that exists only as a `.cmd` or `.bat` file may have to be named with its extension, for example `code.cmd`.

Sample with an editor given in the config file (`.agent/tmp/editor.toml` contains `editor = ["echo", "opened:"]`), and with `FF_EDITOR` taking precedence over it:

```
$ FF_CONFIG=.agent/tmp/editor.toml ff edit vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data
[stderr] editing vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
opened: crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
```

```
$ FF_CONFIG=.agent/tmp/editor.toml FF_EDITOR=echo ff edit vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data
[stderr] editing vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
```

## Tab completion

Bash:

```
$ eval "$(ff completions bash)"
```

Use `eval`, not `source <(ff completions bash)`: on macOS bash 3.2 the `source <(...)` form silently defines nothing. To make it permanent, put the same line in `~/.bashrc`:

```
eval "$(ff completions bash)"
```

In bash, `--flag value` completes values but `--flag=value` does not, because bash splits that word.

What completes:

- Subcommands, long and short flags, and the shell names of `ff completions`.
- The document TYPE (the first positional of `export` and `edit`).
- Document ids: for `export` and `edit` the ids of that TYPE, for `list inflections` the ids of inflection documents, for `check` and the other `list` commands all ids. They are narrowed by the `-l`, `-t` and `--script` you already typed. `-d` completes the same ids.
- Codes for `-l`, `-t` and `--script`: the declared definitions plus the codes used by documents.
- The values of `--format` (`yaml`, `json`) for `export`.
- The tags of grammar files are not completed (`list grammar` and `describe grammar` complete `-l` only).
- `-s` completes section ids (entry ids for inflection documents) once the typed words identify exactly one document (TYPE, id and filters). After a comma it completes only the next piece.
- `-o`, `--editor` and `-p` offer nothing from `ff`; bash falls back to file names.

Completing ids, codes and sections reads every `.ff` file, so it takes about a second or two on a large data set (the author's has about 157 files). Subcommands, flags and TYPE names need no data.

PowerShell (NOT YET VERIFIED: `pwsh` was not available, so the script was never run in PowerShell):

```
ff completions powershell | Out-String | Invoke-Expression
```

To make it permanent, add the same line to your PowerShell profile (the file named by `$PROFILE`). The script calls the same completer as Bash, so it should offer the same candidates; this is not verified.

## Data formats

The file formats are described in the pages of the `doc/` folder; each format is described in exactly one place:

- [doc/ff-container.md](doc/ff-container.md): the `.ff` container (header, `=== id ===` sections, `//` comments).
- [doc/document-bodies.md](doc/document-bodies.md): the bodies of vocabulary, model, text and dialog documents (line shapes, translations, notes, speakers).
- [doc/definition-files.md](doc/definition-files.md): the language and script definition files.
- [doc/grammar-definition.md](doc/grammar-definition.md): the grammar definition file (word classes, categories, values; `ff list grammar`, `ff describe grammar`).
- [doc/grammar-tags.md](doc/grammar-tags.md): the `{Grammar}` tag of vocabulary lines and its checks.
- [doc/inflection-tables.md](doc/inflection-tables.md): inflection tables (document type `inflection`: several words per file, tags assembled from the lemma line, `##` blocks and form lines).
- [doc/export-formats.md](doc/export-formats.md): the export formats (CSV for vocabulary and model, YAML and JSON for inflection).
- [doc/library.md](doc/library.md): reading and writing all five document types from Rust and Python.

## Commands

All of these accept `-p/--path DIR` (repeatable) and `-h/--help`; `ff -V` prints the version. Samples with several data files use `-p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs`.

### Shared options

| Option | Short | `list documents` | `list vocabulary`, `list inflections` | `list languages`, `list scripts` | `check` | `export` | `edit` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `--path DIR` | `-p` | yes | yes | yes | yes | yes | yes |
| positional DOCUMENT | | yes | yes | no | yes | yes (optional) | yes (required) |
| `--document ID` | `-d` | yes | yes | no | yes | yes | yes |
| `--language CODE` | `-l` | yes | yes | no | yes | yes | yes |
| `--translation CODE` | `-t` | yes | yes | no | yes | yes | yes |
| `--script CODE` | none | yes | yes | no | yes | yes | yes |
| `--section ID[,ID]` | `-s` | no | yes | no | no | yes | no |
| `--output FILE\|DIR/` | `-o` | no | no | no | no | yes | no |
| `--force` | none | no | no | no | no | yes | no |
| `--format yaml\|json` | none | no | no | no | no | yes (inflection only) | no |
| `--editor CMD` | none | no | no | no | no | no | yes |
| positional TYPE | | no | no | no | no | yes (required, first) | yes (required, first) |

`ff list grammar` and `ff describe grammar` take only `-p` and a required `-l/--language`; `ff completions SHELL` takes only `-p`.

Ergonomics:

- The same filters work everywhere: `-l/--language` and `--script` select the language and script of the data, `-t/--translation` the language of the translation (a document without a translation never matches), and the DOCUMENT id is exact. They combine with AND. Giving the DOCUMENT both as the positional and as `-d` is a usage error (exit 2).
- `export` and `edit` take the document TYPE first, then the optional DOCUMENT: `ff export TYPE [DOCUMENT]`, `ff edit TYPE DOCUMENT`. TYPE is `vocabulary`, `text`, `dialog`, `model` or `inflection` (`ff export inflection` needs `--format yaml` or `--format json`). It is required and has no default, because the same id normally exists in several types, scripts and translations, and an explicit type keeps the command unambiguous. A missing or unknown TYPE is a usage error (exit 2) that lists the valid types.
- When the filters match several documents of that type, `export` and `edit` use the first by path order and say so on stderr (`; N more match, narrow with --language/--translation/--script`). `check` and `list` cover all matches instead.
- Remaining inconsistencies: `-s` means section (not script, which is long only); zero matches are exit 0 for `list` but a usage error (exit 2) for `check`, `export` and `edit`; `--translation` matches the language only.

### list documents

One row per document, sorted by path:

```
$ ff list documents -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs -l cmn
[stderr] 0 errors, 1 warning; run ff check
DOCUMENT      TYPE        DATA      TRANSLATION  SECTIONS  ITEMS  PATH
demo-cmn      text        cmn-hans  eng-latn     2         3      crates/ff-cli/tests/fixtures/data/cmn-hans/demo-text-eng-latn.ff
demo-hsk      vocabulary  cmn-hans  eng-latn     2         5      crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
demo-hsk      vocabulary  cmn-hans  pol-latn     1         1      crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-pol-latn.ff
demo-isaenko  dialog      cmn-hant  -            1         3      crates/ff-cli/tests/fixtures/data/cmn-hant/demo-dialog-speakerless.ff
```

ITEMS counts entries for vocabulary and model files, body lines (without the title) for text, turns plus narration lines for dialog, and form lines for inflection. A DOCUMENT id narrows the list:

```
$ ff list documents demo-hsk -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs
[stderr] 0 errors, 1 warning; run ff check
DOCUMENT  TYPE        DATA      TRANSLATION  SECTIONS  ITEMS  PATH
demo-hsk  vocabulary  cmn-hans  eng-latn     2         5      crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
demo-hsk  vocabulary  cmn-hans  pol-latn     1         1      crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-pol-latn.ff
```

The `list` commands print a count line on stderr when any file has a problem (here `0 errors, 1 warning; run ff check`) and still exit 0. No match prints nothing on stdout and exits 0.

### list vocabulary

One line per entry of the vocabulary documents (model documents are not listed), with the same filters, plus `-s/--section`:

```
$ ff list vocabulary -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs -l cmn -t eng
[stderr] 0 errors, 1 warning; run ff check
demo-hsk  v01  你好 {interj} [nǐ hǎo] = hello; hi (greeting)
demo-hsk  v01  的 [de] = of; ~'s (possessive particle)
demo-hsk  v01  们 [-men]
demo-hsk  v02  谢谢 {v} = thank you; thanks
demo-hsk  v02  了 [le] = (completed action marker)
```

The columns are the document id, the section id and the entry.

```
$ ff list vocabulary demo-hsk -t eng -s v02 -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs
[stderr] 0 errors, 1 warning; run ff check
demo-hsk  v02  谢谢 {v} = thank you; thanks
demo-hsk  v02  了 [le] = (completed action marker)
```

A section id that exists in none of the matched documents is an error (exit 2) that lists the available ids.

### list inflections

One line per entry of the inflection documents, with the same filters and `-s/--section` (the section is the entry id). The columns are the document id, the entry id, the lemma, the lemma tag and the number of form lines, then the path. The sample uses the file `deu-verbs.ff` of [doc/inflection-tables.md](doc/inflection-tables.md):

```
$ ff list inflections -p ok
DOCUMENT   ID        LEMMA     TAG      FORMS  PATH
deu-verbs  gehen     gehen     V        5      ok/deu-verbs.ff
deu-verbs  sein      sein      V irreg  3      ok/deu-verbs.ff
deu-verbs  der Hund  der Hund  N m      3      ok/deu-verbs.ff
```

### list grammar, describe grammar

`ff list grammar -l LANG` prints the classes and categories of a language as two tables (tags and names only). `ff describe grammar -l LANG [TAG...]` prints names, descriptions and tests as markdown; with no TAG it covers everything. Both read the grammar definition file of the language ([doc/grammar-definition.md](doc/grammar-definition.md), with samples). For a language without a grammar file they print nothing and exit 0; a TAG that is not defined is exit 2.

### list languages, list scripts

The declared codes from the definition files, with the number of documents that use each code and the vocabulary and model entries in those documents. No filters.

```
$ ff list languages -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs
[stderr] 0 errors, 1 warning; run ff check
CODE  NAME        DOCUMENTS  ENTRIES
cmn   Mandarin    4          6
eng   English     0          0
heb   Hebrew      2          5
ind   Indonesian  2          0
pol   Polish      0          0
yue   Cantonese   1          0
```

```
$ ff list scripts -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs
[stderr] 0 errors, 1 warning; run ff check
CODE  NAME             DOCUMENTS  ENTRIES
hans  Simplified Han   3          6
hant  Traditional Han  2          0
hebr  Hebrew           2          5
latn  Latin            2          0
```

### check

Reports problems as `path:line: error|warning[code]: message`, then a summary line.

```
$ ff check -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs
crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: "们 [-men]" has no " = translation"
11 files, 0 errors, 1 warning
```

Diagnostics are sorted by path, then line. Parsing never stops at bad data; every file is checked.

With a DOCUMENT or filters, `ff check` still loads every file (the code checks need all definition files) but prints only the diagnostics of the matching documents, plus the `no-definition-files` warnings. The summary then reads `M of N files`. No matching document is exit 2.

```
$ ff check demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs
crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff:14: warning[vocab-no-translation]: "们 [-men]" has no " = translation"
1 of 11 files, 0 errors, 1 warning
```

```
$ ff check nosuchdoc -p crates/ff-cli/tests/fixtures/data -p crates/ff-cli/tests/fixtures/defs
[stderr] ff: error: no document matches 'nosuchdoc'; run `ff list documents` to see what is available
[exit 2]
```

A directory with broken files shows most of the codes below, and exit code 1:

```
$ ff check -p crates/ff-cli/tests/fixtures/bad
crates/ff-cli/tests/fixtures/bad: warning[no-definition-files]: no language definition files found, so language codes were not checked
crates/ff-cli/tests/fixtures/bad: warning[no-definition-files]: no script definition files found, so script codes were not checked
crates/ff-cli/tests/fixtures/bad/crlf-bad-header.ff:6: error[header-invalid]: did not find expected ',' or ']' at line 6 column 1, while parsing a flow sequence at line 5 column 11
crates/ff-cli/tests/fixtures/bad/duplicate-section.ff:11: error[duplicate-section]: section "a01" appears more than once
crates/ff-cli/tests/fixtures/bad/invalid-utf8.ff:3: error[invalid-utf8]: file is not valid UTF-8: invalid utf-8 sequence of 1 bytes from index 50
crates/ff-cli/tests/fixtures/bad/invalid-yaml.ff:4: error[header-invalid]: did not find expected ',' or ']' at line 4 column 11, while parsing a flow sequence at line 3 column 7
crates/ff-cli/tests/fixtures/bad/missing-data-language.ff:4: error[header-invalid]: data: missing field `language` at line 4 column 3
crates/ff-cli/tests/fixtures/bad/missing-type.ff:1: error[header-invalid]: missing field `type`
crates/ff-cli/tests/fixtures/bad/model-lines.ff:11: warning[model-grammar-tag]: model line "你好 {interj} = hello" has a {grammar} tag, which models do not take
crates/ff-cli/tests/fixtures/bad/model-lines.ff:12: warning[vocab-no-translation]: model line "再见" has no " = translation"
crates/ff-cli/tests/fixtures/bad/unbalanced-bracket.ff:11: error[unbalanced-bracket]: unbalanced {} in "你好 {interj = hello"
crates/ff-cli/tests/fixtures/bad/unbalanced-bracket.ff:11: warning[vocab-no-translation]: "你好 {interj = hello" has no " = translation"
crates/ff-cli/tests/fixtures/bad/unbalanced-bracket.ff:12: error[unbalanced-bracket]: unbalanced [] in "的 [de = of"
crates/ff-cli/tests/fixtures/bad/unbalanced-bracket.ff:12: warning[vocab-no-translation]: "的 [de = of" has no " = translation"
crates/ff-cli/tests/fixtures/bad/unbalanced-bracket.ff:14: warning[vocab-no-translation]: "giả : to pay [=trả]" has no " = translation"
crates/ff-cli/tests/fixtures/bad/unbalanced-bracket.ff:15: error[unbalanced-bracket]: unbalanced [] in "hiệu : store, shop [ = sklep"
crates/ff-cli/tests/fixtures/bad/unbalanced-bracket.ff:15: warning[vocab-no-translation]: "hiệu : store, shop [ = sklep" has no " = translation"
crates/ff-cli/tests/fixtures/bad/unknown-type.ff: error[unknown-type]: unknown document type "poem"
9 files, 10 errors, 8 warnings
[exit 1]
```

| Code | Severity | Meaning |
| --- | --- | --- |
| `unreadable-file` | error | The file cannot be read. |
| `invalid-utf8` | error | The file is not valid UTF-8. |
| `header-invalid` | error | The header is not valid YAML, is empty, or a required field is missing or has the wrong type. |
| `unknown-type` | error | The top-level `type` is not one of the known types. |
| `duplicate-section` | error | A section id appears more than once in a file. |
| `unbalanced-bracket` | error | A `{}` or `[]` pair in a vocabulary or model line is not balanced. |
| `definition-invalid` | error | A definition file or one of its items is malformed (missing `items`, empty `name`, broken YAML). |
| `duplicate-code` | error | A language or script code is defined twice. |
| `undefined-language` | error | A language code in a header is not declared in any language definition file. |
| `undefined-script` | error | A script code in a header is not declared in any script definition file. |
| `vocab-no-translation` | warning | A vocabulary or model line has no ` = translation`. |
| `model-grammar-tag` | warning | A model line has a `{grammar}` tag; models do not take one. |
| `no-definition-files` | warning | No language (or script) definition file was found, so those codes were not checked. |

Code checks for a kind run only when at least one valid item of that kind was loaded.

The codes of grammar definition files (`grammar-*`), grammar tags (`tag-*`) and inflection tables (`inflection-*`) are listed in [doc/grammar-definition.md](doc/grammar-definition.md), [doc/grammar-tags.md](doc/grammar-tags.md) and [doc/inflection-tables.md](doc/inflection-tables.md).

### export

`ff export TYPE [DOCUMENT] [filters] [-s ID[,ID]] [--format yaml|json] [-o FILE|DIR/] [--force]` writes CSV for `vocabulary` and `model`, and YAML or JSON for `inflection`; the formats are described in [doc/export-formats.md](doc/export-formats.md). Before writing, it prints one stderr line that names what it exports: type, id, data language-script, translation language-script (`-` if none), the path and, when several documents matched, how many more. After the export, a stderr line `E errors, W warnings; run ff check` counts the problems of the exported documents (it is silent when there are none).

The samples below show a TAB as `<TAB>` (the `perl` filter in the command only does that for display; without it the output has real tabs).

To stdout:

```
$ ff export vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data | perl -pe 's/\t/<TAB>/g'
[stderr] exporting vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
[stderr] 0 errors, 1 warning; run ff check
Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes
# === v01 ===
你好<TAB>interj<TAB>nǐ hǎo<TAB>hello; hi<TAB>greeting
的<TAB><TAB>de<TAB>of; ~'s<TAB>possessive particle
们<TAB><TAB>-men<TAB><TAB>
# === v02 ===
谢谢<TAB>v<TAB><TAB>thank you; thanks<TAB>
了<TAB><TAB>le<TAB><TAB>completed action marker
```

With several matches the first by path order is exported, and the stderr line counts the rest. Here the document id exists in three documents (data in Cyrillic or Latin script, translated into English or Polish), and `-t pol` picks another one:

```
$ ff export vocabulary demo-multi -p crates/ff-cli/tests/fixtures/export/multi | perl -pe 's/\t/<TAB>/g'
[stderr] exporting vocabulary demo-multi (tur-cyrl -> eng-latn) crates/ff-cli/tests/fixtures/export/multi/a-cyrl/demo-multi.ff; 2 more matches, narrow with --language/--translation/--script
Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes
# === s1 ===
салам<TAB><TAB><TAB>hello<TAB>
```

```
$ ff export vocabulary demo-multi -t pol -p crates/ff-cli/tests/fixtures/export/multi | perl -pe 's/\t/<TAB>/g'
[stderr] exporting vocabulary demo-multi (tur-latn -> pol-latn) crates/ff-cli/tests/fixtures/export/multi/c-latn/demo-multi.ff
Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes
# === s1 ===
selam<TAB><TAB><TAB>czesc<TAB>
```

A TAB inside a field becomes a space (the fixture has `red<TAB>car` in the source):

```
$ ff export vocabulary demo-tab -p crates/ff-cli/tests/fixtures/export/tab | perl -pe 's/\t/<TAB>/g'
[stderr] exporting vocabulary demo-tab (eng-latn -> pol-latn) crates/ff-cli/tests/fixtures/export/tab/demo-tab.ff
Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes
# === t01 ===
red car<TAB>n<TAB><TAB>czerwony samochod<TAB>note one
```

A model has an empty Grammar column:

```
$ ff export model demo-model-tab -p crates/ff-cli/tests/fixtures/export/model | perl -pe 's/\t/<TAB>/g'
[stderr] exporting model demo-model-tab (eng-latn -> pol-latn) crates/ff-cli/tests/fixtures/export/model/demo-model-tab.ff
[stderr] 0 errors, 1 warning; run ff check
Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes
# === m01 ===
red car<TAB><TAB>rd<TAB>czerwony samochod; auto<TAB>note one; note two
bare<TAB><TAB><TAB><TAB>
# === m02 ===
second<TAB><TAB><TAB>drugi<TAB>
```

`-s/--section` selects sections. It is repeatable and comma-separated, the sections are written in file order, and an id matches every section that has it (this fixture has `s02` twice, and its first `s02` has a problem that `ff check` reports):

```
$ ff export vocabulary demo-sections -s s02,s25 -p crates/ff-cli/tests/fixtures/export/sections | perl -pe 's/\t/<TAB>/g'
[stderr] exporting vocabulary demo-sections (tur-latn -> eng-latn) crates/ff-cli/tests/fixtures/export/sections/demo-sections.ff
[stderr] 1 error, 0 warnings; run ff check
Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes
# === s02 ===
w02<TAB><TAB><TAB>t02<TAB>
# === s25 ===
w25<TAB><TAB><TAB>t25<TAB>
# === s02 ===
again<TAB><TAB><TAB>twice<TAB>
```

An unknown section is an error that lists the section ids (the first 20 and the total, if there are more):

```
$ ff export vocabulary demo-hsk -s v03 -p crates/ff-cli/tests/fixtures/data
[stderr] ff: error: section 'v03' not found in demo-hsk (crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff); section ids: v01, v02
[exit 2]
```

`text` and `dialog` have no CSV format:

```
$ ff export text demo-cmn -p crates/ff-cli/tests/fixtures/data
[stderr] ff: error: export supports vocabulary and model documents only (demo-cmn is a text); text and dialog have no CSV format
[exit 2]
```

`inflection` documents are exported as YAML or JSON; `--format` is required for them and not allowed for `vocabulary` and `model`. The sample uses the file `deu-verbs.ff` of [doc/inflection-tables.md](doc/inflection-tables.md) (the output is cut after the first form; the full format is in [doc/export-formats.md](doc/export-formats.md)):

```
$ ff export inflection deu-verbs -s sein --format yaml -p ok
[stderr] exporting inflection deu-verbs (deu-latn -> -) ok/deu-verbs.ff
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
  ...
```

```
$ ff export inflection deu-verbs -p ok
[stderr] ff: error: exporting inflection documents needs --format yaml or --format json
[exit 2]
```

A missing or unknown TYPE, and an id that matches nothing:

```
$ ff export demo-hsk -p crates/ff-cli/tests/fixtures/data
[stderr] error: invalid value 'demo-hsk' for '<vocabulary|text|dialog|model|inflection>'
[stderr]   [possible values: vocabulary, text, dialog, model, inflection]
[stderr] 
[stderr] For more information, try '--help'.
[exit 2]
```

```
$ ff export vocabulary nosuchdoc -p crates/ff-cli/tests/fixtures/data
[stderr] ff: error: no document matches 'nosuchdoc'; run `ff list documents` to see what is available
[exit 2]
```

#### Writing to files

`-o FILE` writes one document to a file. The parent directory must exist (`ff` does not create directories). An existing file is never overwritten unless you pass `--force`:

```
$ mkdir -p .agent/tmp/out
```

```
$ ff export vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data -o .agent/tmp/out/hsk.csv
[stderr] exporting vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
[stderr] 0 errors, 1 warning; run ff check
```

```
$ ff export vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data -o .agent/tmp/out/hsk.csv
[stderr] ff: error: .agent/tmp/out/hsk.csv already exists; use --force to overwrite
[exit 4]
```

```
$ ff export vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data -o .agent/tmp/out/hsk.csv --force
[stderr] exporting vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
[stderr] 0 errors, 1 warning; run ff check
```

```
$ ff export vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data -o .agent/tmp/missing/hsk.csv
[stderr] ff: error: cannot write .agent/tmp/missing/hsk.csv: No such file or directory (os error 2)
[exit 4]
```

`-o DIR/` (a path that ends in a separator, or an existing directory) writes `<file name of the .ff, with extension .csv>` (`.yaml` or `.json` for an inflection export) into that directory:

```
$ ff export vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data -o .agent/tmp/out/
[stderr] exporting vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
[stderr] 0 errors, 1 warning; run ff check
```

```
$ ls .agent/tmp/out
demo-vocabulary-eng-latn.csv
hsk.csv
```

Without a DOCUMENT, `export` exports every document of that TYPE that matches the filters, one CSV per document, and needs `-o DIR/` (the directory must exist). It prints one stderr line per document. Stdout, or `-o` with a file, is exit 2:

```
$ ff export vocabulary -p crates/ff-cli/tests/fixtures/export/all
[stderr] ff: error: exporting all vocabulary documents needs -o DIR/ (a directory); stdout is not supported
[exit 2]
```

```
$ mkdir -p .agent/tmp/out/all
```

```
$ ff export vocabulary -p crates/ff-cli/tests/fixtures/export/all -o .agent/tmp/out/all/
[stderr] exporting vocabulary demo-one (ind-latn -> eng-latn) crates/ff-cli/tests/fixtures/export/all/a-one.ff
[stderr] exporting vocabulary demo-two (ind-latn -> eng-latn) crates/ff-cli/tests/fixtures/export/all/b-two.ff
```

```
$ ls .agent/tmp/out/all
a-one.csv
b-two.csv
```

Existing files stop the whole export, again unless `--force` is given:

```
$ ff export vocabulary -p crates/ff-cli/tests/fixtures/export/all -o .agent/tmp/out/all/
[stderr] ff: error: 2 output files already exist: .agent/tmp/out/all/a-one.csv, .agent/tmp/out/all/b-two.csv; use --force to overwrite
[exit 4]
```

```
$ ff export vocabulary -p crates/ff-cli/tests/fixtures/export/all -o .agent/tmp/out/all/ --force
[stderr] exporting vocabulary demo-one (ind-latn -> eng-latn) crates/ff-cli/tests/fixtures/export/all/a-one.ff
[stderr] exporting vocabulary demo-two (ind-latn -> eng-latn) crates/ff-cli/tests/fixtures/export/all/b-two.ff
```

Documents that would write the same file name are refused, even with `--force`:

```
$ mkdir -p .agent/tmp/out/multi
```

```
$ ff export vocabulary -p crates/ff-cli/tests/fixtures/export/multi -o .agent/tmp/out/multi/
[stderr] ff: error: documents with the same file name would overwrite each other: .agent/tmp/out/multi/demo-multi.csv (from crates/ff-cli/tests/fixtures/export/multi/a-cyrl/demo-multi.ff, crates/ff-cli/tests/fixtures/export/multi/b-latn/demo-multi.ff, crates/ff-cli/tests/fixtures/export/multi/c-latn/demo-multi.ff)
[exit 4]
```

With `-s` in export-all, a document that has none of the selected sections is skipped with a stderr line; an id that exists in no matched document is an error. `--force` without `-o` is ignored.

### edit

`ff edit TYPE DOCUMENT [filters] [--editor CMD]` opens the document's `.ff` file in your editor (see Configuration, Editor), from any directory. It works for every type. DOCUMENT is required. Like `export`, it prints one stderr line before the editor starts, and uses the first match when several documents match. It exits 0 when the editor exits 0; any other editor status, or a signal, is exit 4.

```
$ ff edit vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data --editor echo
[stderr] editing vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
```

A missing DOCUMENT, an editor that cannot start and an editor that fails:

```
$ ff edit vocabulary -p crates/ff-cli/tests/fixtures/data --editor echo
[stderr] ff: error: editing needs a DOCUMENT id (ff edit vocabulary DOCUMENT); run `ff list documents` to see the ids
[exit 2]
```

```
$ ff edit vocabulary demo-hsk -p crates/ff-cli/tests/fixtures/data --editor nonexistent-editor
[stderr] editing vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff; 1 more match, narrow with --language/--translation/--script
[stderr] ff: error: cannot start editor 'nonexistent-editor' (from --editor): No such file or directory (os error 2)
[exit 4]
```

```
$ ff edit vocabulary demo-hsk -t eng -p crates/ff-cli/tests/fixtures/data --editor false
[stderr] editing vocabulary demo-hsk (cmn-hans -> eng-latn) crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff
[stderr] ff: error: editor 'false' exited with status 1
[exit 4]
```

### completions

`ff completions bash|powershell` prints a tab-completion script for that shell (see Tab completion). Any other shell name is a usage error:

```
$ ff completions bash | head -n 3
# Tab completion for ff. Load it with: eval "$(ff completions bash)"
# (bash 3.2 on macOS silently ignores "source <(...)", eval works in every bash.)
# Limitation: bash splits "--flag=value" into three words, so only "--flag value" completes values.
```

```
$ ff completions zsh
[stderr] error: invalid value 'zsh' for '<SHELL>'
[stderr]   [possible values: bash, powershell]
[stderr] 
[stderr]   tip: a similar value exists: 'bash'
[stderr] 
[stderr] For more information, try '--help'.
[exit 2]
```

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success (for `check`: no errors; warnings are allowed). |
| 1 | Data errors: `ff check` found at least one error. |
| 2 | Wrong usage: a command-line error from the parser, an unknown TAG or section id, a selection that matches nothing where a match is required (`check`, `export`, `edit`), a missing or unknown TYPE, a DOCUMENT given twice, `ff export text` or `dialog`, `--format` missing for `inflection` or given for `vocabulary` or `model`, export-all without `-o DIR/` or with `-o` naming a file, `ff edit` without DOCUMENT. |
| 3 | Configuration errors: an invalid config file, no data path configured, no editor configured. |
| 4 | Other runtime errors: a data path or file that cannot be read, a missing output directory, an output file that already exists (without `--force`), two documents writing the same file name, an output file that cannot be written, an editor that cannot be started, or that exits with a non-zero status or is killed by a signal. |

`ff list grammar` and `ff describe grammar` without a TAG print nothing and exit 0 for a language that has no grammar file; an unknown TAG is exit 2, also then. A closed output pipe (`ff export ... | head -1`) is treated as a normal end and exits 0.

## Known limitations

- A line with an unclosed bracket before `=` gets both `unbalanced-bracket` and `vocab-no-translation`. The second message says there is no ` = translation` although a `=` exists inside the bracket.
- When the reader of a pipe closes it (`ff check ... | head -1`), `ff` treats that as a normal end and exits 0, so it hides an exit code 1 of `check`.
- Model parsing and export are verified with fixtures only.
- The library and the Python package were verified on macOS with Python 3.12 only; the Python package does not read `config.toml` (use `PHRASEFORGE_PATH` or pass paths). Writing from a library rewrites a file in one canonical layout and drops `//` comments and blank lines (see [doc/library.md](doc/library.md)).
- Export-all is not transactional: if a write fails after the checks, files written before it stay.
- The check for two documents writing the same file name is case-sensitive. On a case-insensitive file system (Windows, default macOS) `A.csv` and `a.csv` pass it, and the second write then fails with "already exists" after the first file was written.
- `-o FILE --force` can overwrite any file, including a `.ff` data file; there is no guard.
- `export` and `edit` silently use the first of several matches (the stderr line reports it); narrow with `-l`, `-t` or `--script`.
- Completing values is slow on a large data set (it parses every file).
- UNVERIFIED: Windows and Termux (config location, `\` as a separator in `-o`, editor launch, the `.cmd` and `.bat` note), the Android build, the PowerShell completion script, an interactive bash TAB and bash 5.

## CI

A draft workflow exists in `.github/workflows/ci.yml` (`cargo test` on Ubuntu and Windows, an Android cross-build). It has never run: the repository has no remote yet.
