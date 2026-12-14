# Export formats

`ff export` writes three formats: tab-separated CSV for `vocabulary` and `model` documents, and YAML or JSON for `inflection` documents. `text` and `dialog` documents have no export format (`ff export text` is exit 2). The command line, the file names and the stderr lines are the same for all three; the sections below describe each format and the rules that are specific to it.

The samples in the inflection sections were produced by the built `ff` on the file `deu-verbs.ff` of [inflection-tables.md](inflection-tables.md), with the language, script and German grammar files of that page, run with `-p ok`.

## Command line

```
ff export TYPE [DOCUMENT] [filters] [-s ID[,ID]] [--format yaml|json] [-o FILE|DIR/] [--force]
```

- `--format` is required for `inflection` and accepts only `yaml` or `json`. For `vocabulary` and `model` it is a usage error, because they are always CSV. Any other value (for example `csv`) is rejected by the argument parser. All of these are exit 2.
- `-s ID[,ID]` selects sections (vocabulary, model) or entries (inflection) by exact id. Selected items keep file order. An id that exists in no matched document is exit 2.
- Without `-o` the export goes to stdout. `-o FILE` writes that file; `-o DIR/` (a path ending in a separator, or an existing directory) writes `<document file name>.csv`, `.yaml` or `.json` into the directory, for example `deu-verbs.json` for `deu-verbs.ff`. The parent directory must exist.
- Without DOCUMENT, `ff export` exports every matching document of the TYPE, one file per document, and needs `-o DIR/`. Without `-o DIR/` it is exit 2.
- An existing output file stops the export (exit 4) unless you pass `--force`.
- Before writing, `ff` prints one stderr line that names what it exports (`exporting inflection deu-verbs (deu-latn -> -) ok/deu-verbs.ff`). After the export, a stderr line `E errors, W warnings; run ff check` counts the problems of the exported documents; it is silent when there are none. For an inflection export the count includes the tag problems of the exported tables, because the table is written even when its tags are wrong.
- Exit codes: 2 for the usage errors above, 4 for an output that cannot be written (missing directory, existing file without `--force`, two documents with the same output file name). All codes are in the [README](../README.md#exit-codes).

Errors, run with `-p ok`:

```
$ ff export inflection deu-verbs
[stderr] ff: error: exporting inflection documents needs --format yaml or --format json
[exit 2]
$ ff export vocabulary deu-verbs --format yaml
[stderr] ff: error: --format is only for inflection documents; vocabulary documents are always exported as CSV
[exit 2]
$ ff export inflection --format yaml
[stderr] ff: error: exporting all inflection documents needs -o DIR/ (a directory); stdout is not supported
[exit 2]
$ ff export inflection deu-verbs --format yaml -o out/
[stderr] ff: error: out/deu-verbs.yaml already exists; use --force to overwrite
[exit 4]
```

(The last sample ran after the same command had written `out/deu-verbs.yaml`.)

## CSV (vocabulary and model)

- UTF-8 without a byte order mark, LF line endings (also on Windows), TAB-separated, no quoting.
- The first row is the header `Phrase<TAB>Grammar<TAB>Transcription<TAB>Translation<TAB>Notes`.
- Each exported section starts with a one-cell comment row `# === <section id> ===`, followed by one row per entry.
- An entry row has Phrase; Grammar (or empty); Transcription (or empty); the translations joined with `; `; the notes joined with `; `. An empty cell keeps its tabs.
- A TAB inside a field becomes a single space.
- A `model` document exports with the same five columns and an empty Grammar column.

Samples for CSV are in the "export" section of the [README](../README.md).

## YAML and JSON (inflection)

Both formats carry the same data. The output is UTF-8 without a byte order mark, without `\u` escapes (`ɪç` is written as it is), and ends with one LF. Comments of the `.ff` file are never exported, and the header `translation` is not exported (the identification line on stderr shows it).

### Output model

| Key | Meaning |
| --- | --- |
| `document` | The document id. |
| `language` | The data language code. |
| `script` | The data script code. |
| `entries` | The selected entries in file order; each is described below. |

Each entry has:

| Key | Meaning |
| --- | --- |
| `id` | The entry id (the `=== id ===` line). |
| `lemma` | The lemma text. An entry without a lemma line has an empty lemma. |
| `class` | The first word of the lemma tag (the word class). Omitted for an entry without a lemma tag. |
| `tag` | The lemma tag as written. Omitted for an entry without a lemma tag. |
| `transcription` | The transcription of the lemma line. Present only when the lemma line has one. |
| `translation` | The translations of the lemma line, a list (possibly empty). |
| `notes` | The notes of the lemma line, a list (possibly empty). |
| `forms` | The form lines of the entry, in file order. |

Each form has:

| Key | Meaning |
| --- | --- |
| `form` | The form text. |
| `tag` | The full tag: the lemma tag, the tag of the `##` block and the tag of the form line, as assembled for `ff check` (see [inflection-tables.md](inflection-tables.md)). Omitted when it is empty. |
| `values` | The category tag and value tag the full tag stands for, in the category order of the class (see below). |
| `transcription` | The transcription of the form line. Present only when it has one. |
| `notes` | The notes of the form line, a list (possibly empty). |

### Rules

- There are no nulls. A key without a value is absent. The lists `translation` and `notes` are always present, empty if there is nothing to list.
- `values` is omitted when the language has no grammar file, when the full tag is not valid, when the entry has no lemma tag, or when the tag text is empty. The table is still exported in these cases, with `tag` as written, and `ff check` reports the problem.
- `values` keeps the order of the categories of the class in the grammar file, not the order of the tag words. Every value is a string, so the person numbers are `"1"`, `"2"`, `"3"` (JSON) or `'1'` (YAML).
- The unknown marker `g?` (a category written with `?`) is exported as `"?"`.

### YAML

The YAML is written with `serde_norway`. List items are not indented under their parent key (`entries:` is followed by `- id: ...` at the same column); this is valid YAML.

### JSON

The JSON is pretty-printed with 2 spaces.

### Worked example

The same entry in both formats (`ff export inflection deu-verbs -s sein --format yaml -p ok` and `... --format json ...`; the stderr line is not shown):

```yaml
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
  - form: du bist
    tag: V irreg ind pres 2 sg
    values:
      irr: irreg
      mood: ind
      tense: pres
      person: '2'
      number: sg
    notes: []
  - form: wir sind
    tag: V irreg ind pres 1 pl
    values:
      irr: irreg
      mood: ind
      tense: pres
      person: '1'
      number: pl
    notes: []
```

```json
{
  "document": "deu-verbs",
  "language": "deu",
  "script": "latn",
  "entries": [
    {
      "id": "sein",
      "lemma": "sein",
      "class": "V",
      "tag": "V irreg",
      "translation": [
        "być"
      ],
      "notes": [],
      "forms": [
        {
          "form": "ich bin",
          "tag": "V irreg ind pres 1 sg",
          "values": {
            "irr": "irreg",
            "mood": "ind",
            "tense": "pres",
            "person": "1",
            "number": "sg"
          },
          "notes": [
            "irregular"
          ]
        },
        {
          "form": "du bist",
          "tag": "V irreg ind pres 2 sg",
          "values": {
            "irr": "irreg",
            "mood": "ind",
            "tense": "pres",
            "person": "2",
            "number": "sg"
          },
          "notes": []
        },
        {
          "form": "wir sind",
          "tag": "V irreg ind pres 1 pl",
          "values": {
            "irr": "irreg",
            "mood": "ind",
            "tense": "pres",
            "person": "1",
            "number": "pl"
          },
          "notes": []
        }
      ]
    }
  ]
}
```

The entry `gehen` of the same file has a lemma transcription (`transcription: ge:ən`) and a form with a transcription (`transcription: ɪç ge:ə`); both keys appear only there.
