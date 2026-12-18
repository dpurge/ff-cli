# Document bodies

The body of a `.ff` document is the part after the header: the sections that start with an `=== id ===` line. The container (header fields, section lines, line endings, the `//` comment rule) is described in [ff-container.md](ff-container.md); this page describes what the lines inside a section mean for each document type. Inflection bodies have their own page, [inflection-tables.md](inflection-tables.md).

| Type | Body |
| --- | --- |
| `vocabulary` | [Vocabulary and model lines](#vocabulary-and-model-lines), with a `{grammar}` tag. |
| `model` | [Vocabulary and model lines](#vocabulary-and-model-lines), without a grammar tag. |
| `text` | [Text](#text). |
| `dialog` | [Dialog](#dialog). |
| `inflection` | [inflection-tables.md](inflection-tables.md). |

## Vocabulary and model lines

Vocabulary example (`crates/ff-cli/tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff`):

```
document: demo-hsk
type: vocabulary
description: Mandarin demo with grammar tags, transcriptions and a line without translation
data:
  language: cmn
  script: hans
translation:
  language: eng
  script: latn

=== v01 ===
你好 {interj} [nǐ hǎo] = hello; hi (greeting)
的 [de] = of; ~'s (possessive particle)
们 [-men]
```

Vocabulary line shape: `phrase {grammar} [transcription] = tr1; tr2 (notes)`.

- The translation separator is the first `=` outside any `[...]` and `{...}`. A later `=` is part of the translation text (`a = b = c; d` has the translations `b = c` and `d`).
- Translations are split on `;` and trimmed; empty pieces are dropped. A trailing `(...)` on the translation side is split into notes: when the trimmed text ends with `)` and holds a `(`, the last `(` starts the notes, which run to the final `)`. The notes are split on `;` the same way. A `)` with no `(` means no notes.
- The transcription is the last `[...]` and the grammar tag is the last `{...}` before the `=`; everything before them is the phrase.
- The grammar tag is checked by `ff check` against the grammar definition file of the data language, when there is one; see [grammar-tags.md](grammar-tags.md). Without a grammar file the tag is not checked.
- A `model` file uses the same line shape without grammar: `phrase [transcription] = translation (notes)`. A `{grammar}` tag on a model line is the warning `model-grammar-tag`, and the tag is not kept.
- A line without a `=` is still an entry, with no translations, and gets the warning `vocab-no-translation`. A `{}` or `[]` pair that is not balanced before the `=` is the error `unbalanced-bracket`. The codes are listed in the "check" section of the [README](../README.md#check).
- Whole lines that start with `//` are comments (see [ff-container.md](ff-container.md#comments)); blank lines are skipped.

## Text

Text and dialog sections share one rule for the title: a section may start with a `# title` line; the title is optional. In the code the title is the first non-blank line of the section when it starts with `# ` (a hash and a space); a later `# ` line is an ordinary line.

The other lines of a text section are plain lines, kept as they are (nothing in a text body is checked). Blank lines are not counted. A line that starts with `//` is ordinary content in a text body (see [ff-container.md](ff-container.md#comments)).

## Dialog

- A section may start with a `# title` line; the title is optional (same rule as for text).
- A non-indented line `@Name:` starts a turn of that speaker, and `--:` starts a turn with no speaker. Lines indented by two spaces or a tab are the turn body; a blank line ends a paragraph.
- Other lines (for example an indented line before any turn) are narration.

Details from the parser: the speaker name is everything between `@` and the final colon, so a name may contain spaces or colons; `@A: text` (text on the same line) is narration, not a turn, and so is `@:` (no name). An unindented line ends the open turn and is narration. Nothing in a dialog body is checked; an unfinished dialog is kept as it is. `ff list documents` counts turns plus narration lines as ITEMS. A line that starts with `//` is ordinary content in a dialog body (see [ff-container.md](ff-container.md#comments)).
