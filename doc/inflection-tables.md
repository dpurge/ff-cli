# Inflection tables (`type: inflection`)

An inflection document holds the forms of many words or phrases in one file, for example a file of irregular verbs. Each word or phrase is one entry (`=== id ===`) with its own table: a lemma line, optional `##` blocks that set value tags for the lines below them, and form lines. `ff check` validates the tags of every form against the grammar definition of the data language; see [grammar-definition.md](grammar-definition.md) for the definition file and [grammar-tags.md](grammar-tags.md) for the tag rules that apply here too.

`ff check`, `ff list documents`, `ff list inflections` and `ff edit inflection` work on this type. `ff export inflection --format yaml|json` exports the tables (see the section "Export").

All samples below were produced by the built `ff` on the files shown, with a language file (`deu`, `pol`), a script file (`latn`) and the German grammar file described under "The grammar of the samples".

## Header

The header is the same as for other documents (see [ff-container.md](ff-container.md)):

```
document: deu-verbs
type: inflection
description: German verbs and a noun
data:
  language: deu
  script: latn
```

`translation` is optional. A `//` comment line must come after the first `=== id ===` line; before it, the line belongs to the YAML header and is a `header-invalid` error.

## Body

```
=== gehen ===
// one file, several words
gehen {V} [ge:ən] = iść (to go)
## ind pres
ich gehe {1 sg} [ɪç ge:ə]
du gehst {2 sg}
## ind past
ich ging {1 sg}
du gingst {2 sg}
## sub past
ich ginge {1 sg}

=== sein ===
sein {V irreg} = być
## ind pres
ich bin {1 sg} (irregular)
du bist {2 sg}
##
wir sind {ind pres 1 pl}

=== der Hund ===
der Hund {N m} = pies
## sg
der Hund {nom}
dem Hund {dat}
## pl
die Hunde {nom} (plural)
```

This is the file `deu-verbs.ff`; `ff check` on it reports `4 files, 0 errors, 0 warnings` (the four files are this one, the language file, the script file and the grammar file).

### Entry id

`=== id ===` starts an entry. The id is free text (`der Hund` above has a space and the id may hold any characters); it is not checked against any list. Two entries with the same id in one file are the generic error `duplicate-section`, reported at the second one.

### Lemma line

The first line of an entry that is not blank, not a comment and not a `##` line is the lemma line, in the shape of a vocabulary line: `phrase {tag} [transcription] = translation (notes)`.

- The translation is optional; a lemma line without it gets no warning.
- `{tag}` is optional for the parser. When present it carries the class and optionally fixed values: `{V}`, `{V irreg}`, `{N m}`.
- Only the lemma line carries a class (see `inflection-class-token` below).
- A `##` line before the lemma line is a block; the next content line is the lemma.
- An entry with no lemma line is an error (`inflection-no-lemma`).
- An unbalanced bracket in a lemma or form line is reported as `unbalanced-bracket`, as in vocabulary lines (for example `unbalanced [] in "ich gehe {1 xx} [a (b"`).

### Blocks

A line that starts with `##` sets value tags, written after it and separated by spaces: `## ind pres`. The tags stay active for the form lines below until the next `##` line or the end of the entry (`===`). A bare `##` clears them. A block never carries over to the next entry. Extra blanks inside the line do not matter.

### Form lines

Every other line of the entry is a form line: `form {tag} [transcription] (notes)`.

- `{tag}` is optional. A form without a tag has only the lemma and block tags, which were already checked at the `##` line.
- `[transcription]` and `(notes)` are optional; notes are written at the end of the line.
- A form has no translation. A line with ` = translation` is an error (`inflection-form-translation`); the translation is not kept.

### Skipping blocks and forms

The table need not be complete. A block can be left out, a form can have no tag, and a whole tense or person can be missing. Nothing is reported for what is not written.

### Comments

A line whose first non-blank characters are `//` is a comment anywhere in an entry (see [ff-container.md](ff-container.md)). It is not a lemma or a form, it is not validated, and the diagnostics of later lines keep their real line numbers. `//` inside a line stays text.

## The full tag of a form

The tag of a form is assembled from three parts, in this order, and validated as ONE tag exactly like the tag of a vocabulary line:

1. the tokens of the lemma line tag (`V irreg`),
2. the tokens of the active block (`ind pres`),
3. the tokens of the form line (`1 sg`).

`wir sind {ind pres 1 pl}` in the entry `sein` has no active block (the bare `##` cleared it), so its full tag is `V irreg ind pres 1 pl`. The form `du bist {2 sg}` under `## ind pres` has the full tag `V irreg ind pres 2 sg`.

Consequence for the order: the values of a tag must follow the order of the `categories` list of the class. The fixed values of the lemma line come FIRST in the assembled tag, so they must be the values of the first categories of the class, and the block and line values must come after them. A fixed lemma value of a later category than a block value is an order error. For the class `V` of the sample grammar, `categories: [irr, mood, tense, person, number]`:

```
=== d-order ===
sein {V ind} = być
## irreg
ich bin {1 sg}
```

`ff check` reports:

```
deu-bad.ff:15: error[tag-category-order]: entry "d-order", line "## irreg": the tag {V ind irreg} (lemma {V ind} + block "## irreg") is not valid: category irr ("irreg") must come before mood; order for class V: irr mood tense person number
```

The fix is to put the early category in the lemma line and the later ones in the block, as `sein {V irreg}` with `## ind pres` does above. This is why a flag such as `irr` is listed first in the categories of `V`.

## The grammar of the samples

`deu-grammar.ff` has these categories (tag: values) and classes:

| Category | Values |
| --- | --- |
| `irr` | `irreg` |
| `mood` | `ind`, `sub` |
| `tense` | `pres`, `past` |
| `person` | `1`, `2`, `3` |
| `number` | `sg`, `pl` |
| `case` | `nom`, `dat` |
| `gender` | `m`, `f` |

```
classes:
  - { tag: V, name: Verb, kind: word, tests: [x], categories: [irr, mood, tense, person, number] }
  - { tag: N, name: Noun, kind: word, tests: [x], categories: [gender, number, case] }
```

A language without a grammar file is not checked: the tags of its inflection documents produce no diagnostic of any kind, no error and no warning. A copy of `deu-verbs.ff` for `pol` (which has no grammar file in the sample) is reported as `0 errors`, and so is a `pol` file with `chodzić {Q zz} = go`, `## nonsense` and `idę {??}`.

## Diagnostics

All of these are errors; `ff check` exits with code 1 when it finds any (see the exit-code table in the [README](../README.md#exit-codes)). The file `deu-bad.ff` of the samples holds one broken entry per code; the messages are the real output of `ff check` on it.

| Code | Triggered by | Reported at |
| --- | --- | --- |
| `tag-unknown-class` | The first token of the tag is not a class: a wrong class in the lemma line, or a lemma line without a tag whose first value is then read as the class. | lemma line, or the `##` / form line |
| `tag-unknown-value` | A later token is not a value of the language. | lemma line, `##` line or form line |
| `tag-category-not-applicable` | A valid value whose category the class does not use. | lemma line, `##` line or form line |
| `tag-category-order` | A value comes after a value of a later category (the lemma values come first). | `##` line or form line (lemma line when the lemma tag alone is wrong) |
| `tag-category-repeated` | Two values of one category in the assembled tag, also across lemma, block and line. | `##` line or form line (lemma line when the lemma tag alone is wrong) |
| `inflection-class-token` | A class tag is written in a `##` line or a form line. | the `##` line or the form line |
| `inflection-form-translation` | A form line has ` = translation`. | the form line |
| `inflection-no-lemma` | An entry has no lemma line. | the `=== id ===` line |
| `duplicate-section` | Two entries with the same id in one file. | the second `=== id ===` line |

The tag codes are the ones of [grammar-tags.md](grammar-tags.md), with the same order of detection and one diagnostic per tag (the first problem).

Real messages, in the order of the table:

```
deu-bad.ff:42: error[tag-unknown-class]: entry "k-no-tag", line "## ind pres": the tag {ind pres} (block "## ind pres") is not valid: "ind" is not a class tag (it is a category or value tag; the tag must start with a class tag); classes of deu: V N; the lemma line has no {class} tag, so the first tag here is read as the class
deu-bad.ff:8: error[tag-unknown-class]: entry "a-class", lemma "gehen": tag {X} is not valid: "X" is not a class tag; classes of deu: V N
deu-bad.ff:10: error[tag-unknown-value]: entry "b-value", lemma "gehen": tag {V xx} is not valid: "xx" is not a value tag of deu; class V takes: irr: irreg; mood: ind sub; tense: pres past; person: 1 2 3; number: sg pl
deu-bad.ff:30: error[tag-unknown-value]: entry "g-line", form "du gehst": the tag {V ind pres 2 qq} (lemma {V} + block "## ind pres" + line {2 qq}) is not valid: "qq" is not a value tag of deu; class V takes: irr: irreg; mood: ind sub; tense: pres past; person: 1 2 3; number: sg pl
deu-bad.ff:12: error[tag-category-not-applicable]: entry "c-na", lemma "der Hund": tag {N ind} is not valid: "ind" belongs to category mood, which class N does not use; categories of N in order: gender number case
deu-bad.ff:15: error[tag-category-order]: entry "d-order", line "## irreg": the tag {V ind irreg} (lemma {V ind} + block "## irreg") is not valid: category irr ("irreg") must come before mood; order for class V: irr mood tense person number
deu-bad.ff:20: error[tag-category-repeated]: entry "e-repeat", form "ich bin": the tag {V ind pres ind 1 sg} (lemma {V ind} + block "## pres" + line {ind 1 sg}) is not valid: "ind" gives category mood a second time; each category may appear once (order for class V: irr mood tense person number)
deu-bad.ff:33: error[inflection-class-token]: entry "h-class-token", line "## V": class tag "V" is written in a ## line; only the lemma line carries the class (this entry's lemma tag is {V})
deu-bad.ff:37: error[inflection-form-translation]: entry "i-translation", form "ich gehe": a form line has no " = translation"; only the lemma line has one, so remove the part after "="
deu-bad.ff:38: error[inflection-no-lemma]: entry "j-no-lemma" has no lemma line; the first line of an entry is the word or phrase with its {class} tag
deu-bad.ff:44: error[duplicate-section]: section "k-no-tag" appears more than once
```

(`ff check` prints the diagnostics in file order and with the directory of the file in front of `deu-bad.ff`; they are regrouped here by code and shortened to the file name.) A form line that carries a class token in its own `{}` gives the same code, with the words "written in a form line":

```
t.ff:9: error[inflection-class-token]: entry "gehen", form "ich gehe": class tag "V" is written in a form line; only the lemma line carries the class (this entry's lemma tag is {V})
```

### Where a problem is reported

Each problem is reported once, at the line that introduces it, without cascades:

- A problem in the lemma tag alone is reported at the lemma line. The blocks and forms of that entry are then not checked.
- A problem in the lemma plus a block is reported at the `##` line, and only when the lemma tag is valid. The forms under that block are then not checked.
- A problem in the whole tag (lemma + block + line) is reported at the form line, and only when the lemma and the block are valid.
- A form without its own tag is not checked at its line, and a bare `##` is not checked.

In `deu-bad.ff` the entry `f-block` has a bad `## ind xx` with two forms below it; one error is reported, at line 23 (the `##` line), and none for the forms.

## `ff list documents`

An inflection document is listed with its type. SECTIONS is the number of entries and ITEMS is the number of form lines (lemma lines are not counted):

```
$ ff list documents -p ok
DOCUMENT   TYPE        DATA      TRANSLATION  SECTIONS  ITEMS  PATH
deu-verbs  inflection  deu-latn  -            3         11     ok/deu-verbs.ff
```

`gehen` has 5 forms, `sein` 3 and `der Hund` 3.

## `ff list inflections`

One row per entry, in file order, with the columns DOCUMENT, ID, LEMMA, TAG (the lemma tag as written), FORMS (the number of form lines) and PATH:

```
$ ff list inflections -p ok
DOCUMENT   ID        LEMMA     TAG      FORMS  PATH
deu-verbs  gehen     gehen     V        5      ok/deu-verbs.ff
deu-verbs  sein      sein      V irreg  3      ok/deu-verbs.ff
deu-verbs  der Hund  der Hund  N m      3      ok/deu-verbs.ff
```

The filters are the shared ones: a positional DOCUMENT (or `-d/--document`), `-l/--language`, `-t/--translation`, `--script` and `-s/--section ID[,ID]`, where the section is the entry id:

```
$ ff list inflections deu-verbs -s gehen,sein -p ok
DOCUMENT   ID     LEMMA  TAG      FORMS  PATH
deu-verbs  gehen  gehen  V        5      ok/deu-verbs.ff
deu-verbs  sein   sein   V irreg  3      ok/deu-verbs.ff
```

An entry id that exists in none of the matched documents is an error that lists the ids (exit 2):

```
$ ff list inflections -s nope -p ok
ff: error: section 'nope' not found in the 2 selected documents; section ids: gehen, sein, der Hund
```

(That run had a second, `pol`, copy of the file on the path, hence "the 2 selected documents".) No match prints nothing and exits 0, as for the other `list` commands.

## `ff edit inflection`

`ff edit inflection DOCUMENT` opens the file in your editor like for the other types (see "edit" in the [README](../README.md)):

```
$ EDITOR=true ff edit inflection deu-verbs -p ok
editing inflection deu-verbs (deu-latn -> -) ok/deu-verbs.ff
```

## Export

`ff export inflection --format yaml|json` writes the tables with the full tag and the resolved category values of every form. The format, the command line and the rules are described in [export-formats.md](export-formats.md). The CSV export has no format for inflection documents.

## Exit code

`ff check` exits with code 1 when it finds any error of this page, and 0 otherwise. The exit codes of all commands are in the [README](../README.md#exit-codes).
