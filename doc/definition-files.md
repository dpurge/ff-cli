# Language and script definition files

Language and script codes are declared in definition files, not built into the tool. `ff check` compares the codes in document headers with these files. The grammar definition file is a separate kind of file, described in [grammar-definition.md](grammar-definition.md).

A definition file is plain YAML with the extension `.ff` and no `===` sections (for the container of the other `.ff` files, see [ff-container.md](ff-container.md)). The top-level `type` is `language` or `script`; each item has `code`, `name` and an optional `description` (`crates/ff-cli/tests/fixtures/defs/scripts.ff`):

```
type: script
items:
  - code: hans
    name: Simplified Han
  - code: hant
    name: Traditional Han
```

The top-level `type` decides what kind of file it is: `vocabulary`, `text`, `dialog`, `model` and `inflection` are data files, `language` and `script` are definition files, anything else is an error (`unknown-type`). Only files with the extension `.ff` are read.

## Checks

| Code | Severity | Meaning |
| --- | --- | --- |
| `definition-invalid` | error | A definition file or one of its items is malformed (missing `items`, an item with a missing or empty `code` or `name`, broken YAML). |
| `duplicate-code` | error | A language or script code is defined twice, in one file or in two. It is reported at the later definition and names the line of the first. |
| `undefined-language` | error | A language code in a header (`data` or `translation`) is not declared in any language definition file. |
| `undefined-script` | error | A script code in a header (`data` or `translation`) is not declared in any script definition file. |
| `no-definition-files` | warning | No language (or script) definition file was found, so those codes were not checked. |

Code checks for a kind run only when at least one valid item of that kind was loaded. An item that is not valid is reported as `definition-invalid` and dropped; the other items of the file are kept.

`ff list languages` and `ff list scripts` print the declared codes; see "list languages, list scripts" in the [README](../README.md#list-languages-list-scripts).
