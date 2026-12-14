# The `{Grammar}` tag of vocabulary lines

A vocabulary line may carry a grammar tag in curly braces: `phrase {Grammar} [transcription] = translation (notes)`. `ff check` reads the tag against the grammar definition file of the document's data language and reports every tag that the file does not allow. The classes, categories and values come from that file; see [grammar-definition.md](grammar-definition.md) for how to define them.

## Shape

```
{CLASS value value ...}
```

- The first token is a class tag (for example `N`).
- The tokens after it are value tags, separated by spaces. Each value belongs to one category.
- The values follow the order of the class's `categories` list. For a class with `categories: [g, num]` the gender value comes first and the number value second: `{N m sg}`.
- A category may be skipped. The tag then makes no claim about it: `{N f}` says nothing about the number, and `{N pl}` says nothing about the gender.
- At most one value per category. `{N m f}` gives the category `g` twice.
- `<category-tag>?` says that the value of that category is unknown, for example `{N g? sg}`. This is not the same as skipping: the marker keeps its position, so the order rules apply to it too.
- Tags are case-sensitive: `{N m}` is valid, `{N M}` is not, and a class `N` is not `n`.
- A tag is optional. A line without `{}` is not checked.

## Where it applies

- Vocabulary lines, and the lemma and form lines of inflection tables, where the tag of a form is assembled from the lemma line, the `##` block and the form line (see [inflection-tables.md](inflection-tables.md)). Models, texts and dialogs have no grammar tag; a `{...}` on a model line is reported as `model-grammar-tag` (see [document-bodies.md](document-bodies.md#vocabulary-and-model-lines)).
- The grammar file is the one of the document's data language (`data: language:` in its header). A language without a grammar file is not checked at all: its tags produce no diagnostic of any kind, no error and no warning.
- When the grammar file exists, a tag it does not define is an error. This includes legacy class-less tags such as `{f}`: they are errors (`tag-unknown-class`), and the parser has no compatibility path for them.

## Errors

One diagnostic per tag: `ff check` reports the first problem, reading the tag from left to right, and does not look further. The message has the form `tag {N sg m} (deu): detail`, where `deu` is the data language. `ff check` exits with code 1 when it finds any of these errors (see the exit-code table in the [README](../README.md#exit-codes)).

| Code | Triggered by |
| --- | --- |
| `tag-unknown-class` | The first token is not a class tag of the language. This includes a value tag or a category tag in first place, such as `{f}`. |
| `tag-unknown-value` | A later token is not a value tag of the language: a misspelled or wrongly cased value, a category tag written without `?` (the message suggests `g?`), a `<category>?` that names no category, and a bare `?`. |
| `tag-category-not-applicable` | The token is a valid value (or `<category>?`) but its category is not in the `categories` list of the class. |
| `tag-category-repeated` | The token belongs to a category that the tag has already given. |
| `tag-category-order` | The token's category must come before a category that the tag has already given. |

The checks run in this order for each token, and the first one that fails produces the diagnostic: unknown class, then unknown value, then category not applicable, then repeated, then order. For example `{N pl sg}` is reported as repeated (not as order), because both values belong to `num`.

Examples, from `ff check` on the German sample below:

```
bad.ff:11: error[tag-unknown-class]: tag {f} (deu): "f" is not a class tag (it is a category or value tag; the tag must start with a class tag); classes of deu: N V
bad.ff:15: error[tag-unknown-value]: tag {N M} (deu): "M" is not a value tag of deu
bad.ff:16: error[tag-unknown-value]: tag {N g} (deu): "g" is not a value tag of deu (it is a category tag; write "g?" when the value is unknown)
bad.ff:18: error[tag-unknown-value]: tag {N ?} (deu): "?" names no category; "" is not a category tag of deu
bad.ff:20: error[tag-category-not-applicable]: tag {V m} (deu): "m" belongs to category g, which class V does not use; categories of V in order: tns
bad.ff:22: error[tag-category-repeated]: tag {N m f} (deu): "f" gives category g a second time; each category may appear once
bad.ff:23: error[tag-category-order]: tag {N sg m} (deu): category g ("m") must come before num; order for class N: g num
```

## Example

The German grammar file `deu.ff` has the categories `g` (values `m`, `f`, `n`), `num` (values `sg`, `pl`) and `tns` (value `pres`), and the classes `N` (categories `g num`) and `V` (categories `tns`):

```
type: grammar
language: deu
categories:
  - tag: g
    name: Gender
    tests: [x]
    values:
      - { tag: m, name: masculine, tests: [x] }
      - { tag: f, name: feminine, tests: [x] }
      - { tag: n, name: neuter, tests: [x] }
  - tag: num
    name: Number
    tests: [x]
    values:
      - { tag: sg, name: singular, tests: [x] }
      - { tag: pl, name: plural, tests: [x] }
  - tag: tns
    name: Tense
    tests: [x]
    values:
      - { tag: pres, name: present, tests: [x] }
classes:
  - { tag: N, name: Noun, kind: word, tests: [x], categories: [g, num] }
  - { tag: V, name: Verb, kind: word, tests: [x], categories: [tns] }
```

These vocabulary lines are all valid:

```
der Hund {N m sg} = pies
die Katze {N f} = kot
Katzen {N num?} = koty
Haus {N g? sg} = dom
Wasser {N} = woda
das Auto {N n pl} = auto
Haus ohne Tag = dom
gehen {V pres} = isc
```

`{N f}` skips the number, `{N num?}` marks the number as unknown, `{N g? sg}` marks the gender as unknown and gives the number, `{N}` names only the class, and the line without a tag is not checked. `ff check` on a data path that holds this grammar file and a document with these lines reports `0 errors`.

These lines are errors, in the order of the table above:

```
Auto {f} = auto
Auto {N M} = auto
Auto {N g} = auto
Auto {V m} = auto
Auto {N m f} = auto
Auto {N sg m} = auto
```

## Related pages and completion

- Vocabulary and model documents have no yaml or json export; the csv export has a Grammar column. The yaml and json export of inflection tables writes the full tag and its values; see [export-formats.md](export-formats.md).
- Not implemented yet: completion of the class, category and value tags.
