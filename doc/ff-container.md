# The `.ff` file container

A `.ff` file is a YAML header followed by sections. Only files with the extension `.ff` are read; directory symlinks are not followed while searching the data path.

This page describes the container and the `//` comment rule. The line formats of the bodies are described in [document-bodies.md](document-bodies.md) and [inflection-tables.md](inflection-tables.md). Language and script definition files are plain YAML without sections; they are described in [definition-files.md](definition-files.md).

## Layout

```
document: demo-hsk
type: vocabulary
description: Mandarin demo
data:
  language: cmn
  script: hans
translation:
  language: eng
  script: latn

=== v01 ===
你好 {interj} [nǐ hǎo] = hello; hi (greeting)
=== v02 ===
谢谢 {v} = thank you; thanks
```

The header is everything before the first section line. Each section is a section line and every line after it, up to the next section line or the end of the file.

## Header fields

The header is YAML.

| Field | Required | Meaning |
| --- | --- | --- |
| `document` | yes | The document id. It is not unique across files: a document is identified by its id, type, data language and script, translation language and script, and its path. |
| `type` | yes | One of `vocabulary`, `text`, `dialog`, `model`, `inflection`. |
| `description` | no | Free text. |
| `data` | yes | `language` and `script` codes of the content; both are required. |
| `translation` | no | `language` and `script` codes of the translations (used by vocabulary and model files); both are required when `translation` is present. |

A missing or mistyped required field is `header-invalid`; a `type` that is not a known document type or definition type is `unknown-type`. Language and script codes are checked against the language and script definition files (`undefined-language`, `undefined-script`). Section ids must be unique within a file (`duplicate-section`).

## Document types

| Type | Body described in |
| --- | --- |
| `vocabulary` | [document-bodies.md](document-bodies.md#vocabulary-and-model-lines); the grammar tag is described in [grammar-tags.md](grammar-tags.md). |
| `model` | [document-bodies.md](document-bodies.md#vocabulary-and-model-lines) (the same line shape without grammar). |
| `text` | [document-bodies.md](document-bodies.md#text). |
| `dialog` | [document-bodies.md](document-bodies.md#dialog). |
| `inflection` | [inflection-tables.md](inflection-tables.md): several words or phrases per file, with the assembled tags checked against the grammar definition of the data language. |

The files `type: language` and `type: script` are definition files, not documents; they have no sections.

## Section lines

A section line is `=== id ===`. A line is a section line when, after trimming blanks at both ends, it starts and ends with `===` and is at least 6 characters long. The id is the text between the `=` runs, trimmed. A section line may be indented, and `===` inside a line (`x === y`) does not start a section. A file with no section line is all header and has no sections. Several sections with the same id are reported at the second and later occurrences.

## Line endings and BOM

- A leading UTF-8 byte order mark is removed before parsing.
- LF and CRLF line endings are both accepted; the trailing `\r` is not part of a line.
- Diagnostics use the real 1-based line number of the file, with or without a BOM or CRLF.
- A file that is not valid UTF-8 is `invalid-utf8`, reported at the line of the first invalid byte.

## Comments

A line whose first non-blank characters are `//` is a comment.

- The rule applies to `vocabulary`, `model` and `inflection` bodies only. The header, `text` bodies and `dialog` bodies are unchanged: a line that starts with `//` there is ordinary content.
- Only whole lines are comments. `//` inside a line stays text, so `see http://x.y = a` and `מֵבִין = understands // trailing` are entries as written.
- A comment may be indented, and may stand anywhere in a body: between the section line and the first entry, between entries, or last.
- A commented section line (`//=== a02 ===`) is not a section start. Its line is a comment inside the section above it.
- Commented lines are not entries: they are not validated (an unbalanced `{` or `[` in a comment is not reported), and they are not counted by `ff list` or exported.
- Diagnostics for later lines keep their real line numbers.

Example:

```
document: demo
type: vocabulary
data:
  language: heb
  script: hebr
translation:
  language: eng
  script: latn

=== a01 ===
// checked against the textbook {
אוֹמֵר = says
  // an indented comment
//=== a02 ===
מֵבִין = understands // trailing text stays
=== a02 ===
מִצְטַעֵר = is sorry
```

This file has two sections, `a01` and `a02`. `a01` has two entries (`אוֹמֵר` and `מֵבִין`); `a02` has one. The `{` in the first comment is not reported.

## Language and script definition files

The files `type: language` and `type: script` are described in [definition-files.md](definition-files.md).
