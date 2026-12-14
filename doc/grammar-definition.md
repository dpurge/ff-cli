# The grammar definition file

A grammar definition file lists the word classes, grammatical categories and category values of one language. It is plain YAML in a `.ff` file, like the language and script definition files, and has no `=== id ===` sections (see [ff-container.md](ff-container.md) for the container).

What works today: `ff` reads the file, `ff check` validates it, and `ff list grammar` and `ff describe grammar` show it. `ff check` also validates the `{Grammar}` tags of vocabulary lines against the file; the tag syntax is described in [grammar-tags.md](grammar-tags.md).

## Finding the file

- A file is a grammar definition when its header has the top-level line `type: grammar`. It needs `language: <code>`.
- There is one file per language. It may be anywhere under the data path. The file name does not matter.
- A second file for the same language is an error (`grammar-duplicate-file`, reported at the later file). The commands use the first file found, in path order.
- The language must be declared in a language definition file. This is checked only when at least one language definition file is loaded; with none, an unknown language is not reported.

## Layout

```
type: grammar
language: deu
categories:
  - tag: ...
classes:
  - tag: ...
```

- `categories` come first and `classes` second. A file that writes `classes` before `categories` is an error (`grammar-invalid`, reported at the `classes` line).
- A missing `categories` or `classes` key is the same as an empty list.
- Keys that `ff` does not know are ignored, at every level, as in language and script files. A misspelled key is therefore not reported. For example `test:` instead of `tests:` gives a `grammar-no-tests` warning, not an unknown-key error.

## Fields

Every class, category and value has `tag`, `name`, `tests` and `description`.

| Field | Required | Meaning |
| --- | --- | --- |
| `tag` | yes | The short identifier used in `{...}` tags. Rules below. |
| `name` | yes | Human-readable name. A missing or empty `name` is `grammar-missing-field`. |
| `tests` | warning if missing or empty | A list of markdown strings: how to check that the item applies. |
| `description` | no | Free text, shown by `ff describe grammar`. |

Categories also have:

| Field | Required | Meaning |
| --- | --- | --- |
| `values` | yes, at least one | A list of values, each with the four fields above. A one-value category works as a flag. |

Classes also have:

| Field | Required | Meaning |
| --- | --- | --- |
| `kind` | yes | `word` or `phrase`. |
| `categories` | yes | The category tags the class uses, in writing order. Each must be a defined category and may be listed once. An empty list (`categories: []`) is accepted. |

## Tag rules

- A tag is case-sensitive: `n` and `N` are different tags.
- A tag contains no whitespace and none of the characters `{ } [ ] ( ) = ; , ?`.
- A tag does not start with `##` or `//`.
- A tag is unique within the file across classes, categories and values. In particular a category and one of its values cannot share a tag, and neither can a class and a category. The first use wins; each later use is `grammar-duplicate-tag`, and its message names the line of the first use.

## Example

A complete German file that `ff check` accepts without errors or warnings. Every class, category and value has `tests`. The tag `num` is the category Number; the tag `n` is already the value neuter of Gender, so the two cannot share it.

```
type: grammar
language: deu
categories:
  - tag: g
    name: Gender
    description: Grammatical gender of a noun.
    tests: [ "Check the article: *der*, *die*, *das*" ]
    values:
      - { tag: m, name: masculine, tests: [ "Takes *der*" ] }
      - { tag: f, name: feminine,  tests: [ "Takes *die*" ] }
      - { tag: n, name: neuter,    tests: [ "Takes *das*" ] }
  - tag: num
    name: Number
    tests: [ "Is there one or more than one?" ]
    values:
      - { tag: sg, name: singular, tests: [ "Takes the singular article" ] }
      - { tag: pl, name: plural, tests: [ "Takes *die* for every gender" ] }
  - tag: irr
    name: Irregular
    tests: [ "Forms deviate from the regular pattern" ]
    values:
      - { tag: irr_v, name: irregular, tests: [ "Check the principal parts" ] }
classes:
  - tag: N
    name: Noun
    kind: word
    description: A word that names a person, thing or idea.
    tests: [ "Names a person, thing or idea", "Takes an article and has a plural" ]
    categories: [g, num]
  - tag: NP
    name: Noun phrase
    kind: phrase
    tests: [ "Head is a noun, with modifiers" ]
    categories: [g, num]
  - tag: V
    name: Verb
    kind: word
    tests: [ "Denotes an action or state" ]
    categories: [irr]
```

## Problems and diagnostic codes

`ff check` reports every problem with the file, the line and a code. The description and tests of an item do not affect these checks beyond what is listed.

| Code | Severity | Raised when |
| --- | --- | --- |
| `grammar-duplicate-tag` | error | A tag is already used by an earlier class, category or value of the file. |
| `grammar-invalid-tag` | error | A tag contains whitespace or one of `{}[]()=;,?`, or starts with `##` or `//`. |
| `grammar-unknown-category` | error | A class lists a category tag that is not defined in the file. |
| `grammar-repeated-category` | error | A class lists the same category tag more than once (reported for the second and later mentions). |
| `grammar-unknown-kind` | error | A class has a `kind` other than `word` or `phrase`. |
| `grammar-missing-field` | error | A class, category or value has no or an empty `tag` or `name`; a class has no `kind`; a class has no `categories` list. |
| `grammar-no-values` | error | A category has no `values` or an empty list. |
| `grammar-invalid` | error | The file has no or an empty `language`; `classes` come before `categories`; the top level is not a mapping of `language`, `categories` and `classes`; or an item (class, category, value) is not a mapping of the expected fields, for example a plain string or a `tests` that is not a list. |
| `grammar-duplicate-file` | error | A second grammar file exists for the same language; the message names the first file. |
| `grammar-no-tests` | warning | A class, category or value has a missing or empty `tests` list. One warning per item. |
| `undefined-language` | error | The `language` of the file is not defined in any language file (only when language definition files are loaded). The same code is used for documents. |
| `definition-invalid` | error | The YAML of a file that declares `type: grammar` cannot be read. The file is recognised by its `type: grammar` line even then. The same code is used for language and script files. |

Line numbers are the line of the item's `- ` (or of the `language:` key for the file-level problems). An item written as `- { tag: m, name: masculine }` has its own line. A whole list written in flow style (`values: [ { ... }, { ... } ]`) has no `- ` per item, so its items report the line of the category (for `categories` and `classes`, the line of the key), and their numbers are coarser.

## What happens to a faulty item

`ff` keeps as much of the file as it can, so the commands still show it.

- Dropped (not in the data): an item that is not a mapping, an item with a missing or empty `tag` or `name`, a class with a missing or unknown `kind`, and a class with no `categories` list. A class dropped for its `kind` or `categories` still reserves its tag, so a later use of it is a duplicate.
- Kept: an item with an invalid tag, an item with a duplicate tag (both copies are kept), a class that names unknown or repeated categories, a category with no values, and an item with no tests.
- A file with no `language`, or whose top level is not a mapping, gives no grammar at all.

## `ff list grammar`

```
ff list grammar -l LANG
```

Prints the data of the grammar of language `LANG` and nothing else: a classes table (TAG, NAME, KIND, CATEGORIES), a blank line, and a categories table (TAG, NAME, VALUES). Rows keep file order; the categories and values are space-separated tags. Descriptions and tests are not shown; use `ff describe grammar` for them. `-l` is required.

With the German file above:

```
$ ff list grammar -l deu
TAG  NAME         KIND    CATEGORIES
N    Noun         word    g num
NP   Noun phrase  phrase  g num
V    Verb         word    irr

TAG  NAME       VALUES
g    Gender     m f n
num  Number     sg pl
irr  Irregular  irr_v
```

## `ff describe grammar`

```
ff describe grammar -l LANG [TAG...]
```

Prints names, descriptions and tests as markdown. With no `TAG` it covers every category, value and class; categories come first (each followed by its values), then classes, all in file order. A `TAG` may be a class, a category or a value; a category tag also prints all its values, and tags print once each in file order, whatever the order on the command line.

- A category is `## Category <tag> — <name>`, a value `### Value <tag> — <name>`, a class `## Class <tag> — <name> (<kind>)` followed by a `Categories:` line.
- The description, when there is one, follows the heading line. A blank line separates it from `Tests:`.
- `Tests:` lists one bullet per test, as written; an item with no tests prints `Tests: none`.

One class and one category (with its values):

```
$ ff describe grammar -l deu g N
## Category g — Gender
Grammatical gender of a noun.

Tests:
- Check the article: *der*, *die*, *das*

### Value m — masculine
Tests:
- Takes *der*

### Value f — feminine
Tests:
- Takes *die*

### Value n — neuter
Tests:
- Takes *das*

## Class N — Noun (word)
Categories: g num

A word that names a person, thing or idea.

Tests:
- Names a person, thing or idea
- Takes an article and has a plural
```

A single value:

```
$ ff describe grammar -l deu sg
### Value sg — singular
Tests:
- Takes the singular article
```

## Exit codes and stderr

The exit codes follow the table in the [README](../README.md#exit-codes).

| Case | Result |
| --- | --- |
| Success | exit 0 |
| `-l` missing | exit 2 (usage error) |
| The language has no grammar file | exit 0, nothing on stdout (for `list grammar`, and for `describe grammar` without a `TAG`) |
| `describe grammar` with a `TAG` that is no class, category or value of the language (tags are case-sensitive) | exit 2, nothing on stdout; also when the language has no grammar file |
| No data path configured | exit 3 |

```
$ ff list grammar -l pol
$ echo $?
0
$ ff describe grammar -l deu X
ff: error: no class, category or value with the tag "X" in the grammar of "deu"; run `ff list grammar -l deu` to see the tags
$ echo $?
2
$ ff describe grammar -l pol X
ff: error: no class, category or value with the tag "X" in the grammar of "pol"; run `ff list grammar -l pol` to see the tags
$ echo $?
2
```

Both commands print only the data, never the definition diagnostics. When the loaded files have problems, they end with the usual stderr line, for example `1 error, 0 warnings; run ff check`; `ff check` shows the problems themselves.

## Related pages and completion

- Inflection tables, their checks, `ff list inflections` and the yaml and json export are described in [inflection-tables.md](inflection-tables.md) and [export-formats.md](export-formats.md).
- Not implemented yet: completion of the grammar tags. Completion offers the `list grammar` and `describe grammar` subcommands and their flags and, for `-l`, the language codes, but not the tags.
