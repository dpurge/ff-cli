# Using the data as a library (Rust and Python)

The data that `ff` manages can be read, changed and created from your own programs, with the same parser, the same checks and the same file layout as the `ff` command. There are two ways in, over one Rust library:

| What | Where | For |
| --- | --- | --- |
| `ff-core` | `crates/ff-core` | Rust programs: the model of the five document types, `Catalog::load`, selection, the checks of `ff check`, and the writer. |
| `ff` (Python package) | `crates/ff-py` | Python scripts: the same, as plain dataclasses (`ff.Vocabulary`, `ff.Dialog`, ...). It is a thin layer; all rules live in `ff-core`. |

A document is only written when it is valid: the writer reads its own output back with the parser of `ff check`, and refuses (with the diagnostics, writing nothing) when the text would not read back as the document you gave it, or when `ff check` would report an error for it. So a script cannot produce a `.ff` file that `ff check` rejects.

## Install

### Python

You need Python 3.12 or newer, a Rust toolchain (`rustup`, which provides `cargo`) and [`uv`](https://docs.astral.sh/uv/). The package is built from this repository; it is not published anywhere.

```sh
git clone https://github.com/dpurge/ff-cli.git
cd ff-cli
uv venv .venv
source .venv/bin/activate        # Windows: .venv\Scripts\activate
uv pip install ./crates/ff-py    # builds the Rust extension with maturin; takes a few seconds
python -c "import ff; print(ff.Vocabulary)"
```

To work on the package itself, install it in development mode instead; Rust changes then need a rebuild with the same command:

```sh
uv pip install maturin pytest
cd crates/ff-py
maturin develop                   # add --release for speed
python -m pytest                  # the package's tests
```

Python 3.12 is the only version tested. Windows and Termux (Android) are not tested for the Python package.

### Rust

`ff-core` is not on crates.io. Add it to your `Cargo.toml` as a path dependency on your clone of the repository:

```toml
[dependencies]
ff-core = { path = "/path/to/ff-cli/crates/ff-core" }
```

Then `use ff_core::...`. The API documentation is built with `cargo doc -p ff-core --open`.

## The data directories

Both APIs load every `.ff` file under some directories (recursively, directory symlinks are not followed), exactly like `ff --path`.

- Python: `ff.open(["dat", "more-dat"])`. Without an argument, the directories of the environment variable `PHRASEFORGE_PATH` are used (separated by the OS path separator). The `config.toml` of `ff` is not read by the Python package.
- Rust: `Catalog::load(&[PathBuf::from("dat")])`.

The directories should hold your language, script and grammar definition files too: they are what a document is checked against when it is written. Without them only the structure is checked, and the result carries the two `no-definition-files` warnings.

A file that cannot be parsed is skipped when loading (like in `ff list`); run `ff check` to see why.

## Finding a document

A document is identified by its id, its type, the language and script of its data, and its translation. The id alone is not unique (the same `document:` id is used in several files), so a lookup that matches several documents fails and lists their paths; narrow it with `language`, `translation` or `script`.

```py
import ff

library = ff.open(["data"])
library.documents()                                   # every document: a DocumentInfo each
library.documents("vocabulary", language="deu")       # filter by type, language, translation, script
library.vocabulary("animals", language="deu", translation="pol")
library.document("dialog", "market")                  # the same for any type
```

`library.vocabulary(...)`, `.model(...)`, `.text(...)`, `.dialog(...)` and `.inflection(...)` return objects of the class of that type. `ff.DocumentNotFoundError` and `ff.AmbiguousDocumentError` (both a `LookupError`) report a lookup that found none or several.

## Writing, saving and what is checked

| Python | Rust | |
| --- | --- | --- |
| `doc.write(path, library, overwrite=False)` | `write_file(path, &header, &body, Some(&catalog), ending, overwrite)` | Writes a new file; an existing file is an error unless `overwrite`. With `overwrite`, the text goes to `<path>.tmp` first and replaces the file by a rename, so a failure leaves the old file whole. |
| `doc.save(library)` | `write_file(.., overwrite = true)` | Writes the document back to the file it was read from, keeping that file's line ending (LF or CRLF). |
| `doc.check(library)` | `render(...)` | The diagnostics `ff check` would give, without writing anything. |

The `library` argument (`catalog` in Rust) supplies the definitions and grammars to check against; a document loaded from a library remembers it. Warnings (for example a vocabulary line without a translation) are returned and the file is written; errors raise `ff.ValidationError` (its `.diagnostics` list every finding, `str(diagnostic)` is the line `ff check` prints) or return `WriteError::Invalid { diagnostics }` in Rust, and nothing is written.

A file is rewritten in one canonical layout: the YAML header, a blank line, then each section as `=== id ===` and its lines. Therefore a rewrite drops `//` comments and blank lines of the old file, and it writes the inflection `##` lines from the forms (a `##` block with no form below it disappears). Line numbers are not part of a document: items you create have none. `ff.Entry.line` and similar fields hold the line an item was read from and are ignored when comparing and writing.

## Samples

Every `python` block below is run in order by the test suite of the package, in an empty directory, and every `rust` block is compiled and run by `cargo test -p ff-core --doc`, so the samples stay correct. Each Rust block is a complete program; each Python block starts with `import ff` and reuses the `data` directory of the first block.

### Set up the definitions (Python)

The language, script and grammar definition files make the checks complete. The grammar below knows nouns with a gender, a number and a case; see [grammar-definition.md](grammar-definition.md) for the file format.

```python
from pathlib import Path

data = Path("data")
data.mkdir(exist_ok=True)
(data / "languages.ff").write_text(
    "type: language\nitems:\n  - { code: deu, name: German }\n  - { code: pol, name: Polish }\n"
)
(data / "scripts.ff").write_text("type: script\nitems:\n  - { code: latn, name: Latin }\n")
(data / "grammar.ff").write_text(
    """\
type: grammar
language: deu
categories:
  - { tag: g, name: Gender, tests: [t], values: [ { tag: m, name: masculine, tests: [t] }, { tag: f, name: feminine, tests: [t] } ] }
  - { tag: n, name: Number, tests: [t], values: [ { tag: sg, name: singular, tests: [t] }, { tag: pl, name: plural, tests: [t] } ] }
  - { tag: c, name: Case, tests: [t], values: [ { tag: nom, name: nominative, tests: [t] }, { tag: gen, name: genitive, tests: [t] } ] }
classes:
  - { tag: N, name: Noun, kind: word, tests: [t], categories: [g, n, c] }
"""
)
```

### Vocabulary

Lines of `phrase {grammar} [transcription] = translations (notes)`; see [document-bodies.md](document-bodies.md#vocabulary-and-model-lines). The grammar tag is checked against the grammar file of the data language.

Python: write a new document, then read it, change it and save it.

```python
import ff

doc = ff.Vocabulary(
    "animals", data=("deu", "latn"), translation=("pol", "latn"), description="German animals"
)
lesson = doc.add_section("lesson-1")
lesson.add("der Hund", grammar="N m", translations=["pies"])
lesson.add("die Katze", grammar="N f", translations=["kot"], notes=["domestic"])
doc.write("data/animals-vocabulary-pol-latn.ff", ff.open(["data"]), overwrite=True)

library = ff.open(["data"])     # open again: the library only knows the files it loaded
doc = library.vocabulary("animals", language="deu", translation="pol")
for section in doc.sections:
    for entry in section.entries:
        print(section.id, entry.phrase, entry.grammar, entry.translations)
doc.sections[0].entries[0].translations = ["pies", "pieseł"]
doc.save()                      # back to the same file, with the library it came from
```

Rust:

```rust
use std::error::Error;
use std::fs;

use ff_core::catalog::Catalog;
use ff_core::model::{Body, DocType, Header, LangScript, Section, VocabularyEntry};
use ff_core::write::{LineEnding, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join("ff-doc-vocabulary");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;

    let header = Header {
        document: "animals".into(),
        doc_type: DocType::Vocabulary,
        description: Some("German animals".into()),
        data: LangScript { language: "deu".into(), script: "latn".into() },
        translation: Some(LangScript { language: "pol".into(), script: "latn".into() }),
    };
    let body = Body::Vocabulary(vec![Section {
        id: "lesson-1".into(),
        line: None,
        items: vec![VocabularyEntry {
            phrase: "der Hund".into(),
            grammar: Some("N m".into()),
            transcription: None,
            translations: vec!["pies".into()],
            notes: vec![],
            line: None,
        }],
    }]);
    // `None`: no catalog, so only the structure is checked (see "Checking against your definitions").
    let path = dir.join("animals-vocabulary-pol-latn.ff");
    let warnings = write_file(&path, &header, &body, None, LineEnding::Lf, false)?;
    println!("{} warnings", warnings.len());

    let catalog = Catalog::load(&[dir])?;
    for document in &catalog.documents {
        if let Body::Vocabulary(sections) = &document.body {
            for section in sections {
                for entry in &section.items {
                    println!("{}: {} = {:?}", section.id, entry.phrase, entry.translations);
                }
            }
        }
    }
    Ok(())
}
```

### Model

Like vocabulary lines without a grammar tag: `phrase [transcription] = translations (notes)`.

Python:

```python
import ff

library = ff.open(["data"])
doc = ff.Model("patterns", data=("deu", "latn"), translation=("pol", "latn"))
doc.add_section("have").add("Ich habe ein Buch", translations=["Mam książkę"], notes=["pattern"])
doc.write("data/patterns-model-pol-latn.ff", library, overwrite=True)

doc = ff.open(["data"]).model("patterns")
for entry in doc.sections[0].entries:
    print(entry.phrase, entry.translations)
```

Rust:

```rust
use std::error::Error;
use std::fs;

use ff_core::catalog::Catalog;
use ff_core::model::{Body, DocType, Header, LangScript, ModelEntry, Section};
use ff_core::write::{LineEnding, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join("ff-doc-model");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;

    let header = Header {
        document: "patterns".into(),
        doc_type: DocType::Model,
        description: None,
        data: LangScript { language: "deu".into(), script: "latn".into() },
        translation: Some(LangScript { language: "pol".into(), script: "latn".into() }),
    };
    let body = Body::Model(vec![Section {
        id: "have".into(),
        line: None,
        items: vec![ModelEntry {
            phrase: "Ich habe ein Buch".into(),
            transcription: None,
            translations: vec!["Mam książkę".into()],
            notes: vec!["pattern".into()],
            line: None,
        }],
    }]);
    write_file(&dir.join("patterns.ff"), &header, &body, None, LineEnding::Lf, false)?;

    let catalog = Catalog::load(&[dir])?;
    for document in &catalog.documents {
        if let Body::Model(sections) = &document.body {
            for entry in sections.iter().flat_map(|section| &section.items) {
                println!("{} = {:?}", entry.phrase, entry.translations);
            }
        }
    }
    Ok(())
}
```

### Text

Sections with an optional `# title` and plain lines (nothing in a text body is checked); see [document-bodies.md](document-bodies.md#text).

Python:

```python
import ff

library = ff.open(["data"])
doc = ff.Text("story", data=("deu", "latn"), translation=("pol", "latn"))
doc.add_section("chapter-1", title="Der Markt", lines=["Anna geht zum Markt.", "Sie kauft Brot."])
doc.add_section("chapter-2", lines=["A section without a title."])
doc.write("data/story-text-pol-latn.ff", library, overwrite=True)

doc = ff.open(["data"]).text("story")
for section in doc.sections:
    print(section.id, section.title, section.lines)
doc.sections[0].lines.append("Dann geht sie nach Hause.")
doc.save()
```

Rust:

```rust
use std::error::Error;
use std::fs;

use ff_core::catalog::Catalog;
use ff_core::model::{Body, DocType, Header, LangScript, Located, Text, TextSection};
use ff_core::write::{LineEnding, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join("ff-doc-text");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;

    let located = |value: &str| Located { value: value.into(), line: None };
    let header = Header {
        document: "story".into(),
        doc_type: DocType::Text,
        description: None,
        data: LangScript { language: "deu".into(), script: "latn".into() },
        translation: Some(LangScript { language: "pol".into(), script: "latn".into() }),
    };
    let body = Body::Text(vec![TextSection {
        id: "chapter-1".into(),
        line: None,
        text: Text {
            title: Some(located("Der Markt")),
            lines: vec![located("Anna geht zum Markt."), located("Sie kauft Brot.")],
        },
    }]);
    write_file(&dir.join("story.ff"), &header, &body, None, LineEnding::Lf, false)?;

    let catalog = Catalog::load(&[dir])?;
    for document in &catalog.documents {
        if let Body::Text(sections) = &document.body {
            for section in sections {
                let title = section.text.title.as_ref().map(|title| title.value.as_str());
                println!("{} {:?}", section.id, title);
                for line in &section.text.lines {
                    println!("  {}", line.value);
                }
            }
        }
    }
    Ok(())
}
```

### Dialog

Sections of turns (`@Name:` or `--:` for an anonymous speaker, with indented lines in paragraphs) and narration lines; see [document-bodies.md](document-bodies.md#dialog).

Python:

```python
import ff

library = ff.open(["data"])
doc = ff.Dialog("market", data=("deu", "latn"), translation=("pol", "latn"))
scene = doc.add_section("scene-1", title="Am Markt")
scene.add_narration("Anna trifft Paul.")
scene.add_turn("Anna", ["Hallo!", "Wie geht's?"], "A second paragraph of the same turn.")
scene.add_turn("Paul", "Gut, danke.")
scene.add_turn(None, "An anonymous speaker.")
doc.write("data/market-dialog-pol-latn.ff", library, overwrite=True)

doc = ff.open(["data"]).dialog("market")
for item in doc.sections[0].items:
    if isinstance(item, ff.Turn):
        print(item.speaker, item.paragraphs)
    else:
        print("narration:", item.text)
```

Rust:

```rust
use std::error::Error;
use std::fs;

use ff_core::catalog::Catalog;
use ff_core::model::{
    Body, Dialog, DialogItem, DialogSection, DocType, Header, LangScript, Located, Turn,
};
use ff_core::write::{LineEnding, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join("ff-doc-dialog");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;

    let located = |value: &str| Located { value: value.into(), line: None };
    let header = Header {
        document: "market".into(),
        doc_type: DocType::Dialog,
        description: None,
        data: LangScript { language: "deu".into(), script: "latn".into() },
        translation: Some(LangScript { language: "pol".into(), script: "latn".into() }),
    };
    let body = Body::Dialog(vec![DialogSection {
        id: "scene-1".into(),
        line: None,
        dialog: Dialog {
            title: Some(located("Am Markt")),
            items: vec![
                DialogItem::Narration(located("Anna trifft Paul.")),
                DialogItem::Turn(Turn {
                    speaker: Some("Anna".into()),
                    paragraphs: vec![vec![located("Hallo!"), located("Wie geht's?")]],
                    line: None,
                }),
                DialogItem::Turn(Turn {
                    speaker: None, // an anonymous turn, written as `--:`
                    paragraphs: vec![vec![located("Gut, danke.")]],
                    line: None,
                }),
            ],
        },
    }]);
    write_file(&dir.join("market.ff"), &header, &body, None, LineEnding::Lf, false)?;

    let catalog = Catalog::load(&[dir])?;
    for document in &catalog.documents {
        if let Body::Dialog(sections) = &document.body {
            for item in sections.iter().flat_map(|section| &section.dialog.items) {
                match item {
                    DialogItem::Turn(turn) => println!("{:?}: {} paragraph(s)", turn.speaker, turn.paragraphs.len()),
                    DialogItem::Narration(line) => println!("narration: {}", line.value),
                }
            }
        }
    }
    Ok(())
}
```

### Inflection

Several words per file; each entry has a lemma line, forms, and `##` lines that set value tags for the forms below them; see [inflection-tables.md](inflection-tables.md). The complete tag of a form is the lemma tag, the block tags and the form's own tag, and is checked against the grammar. In Python a form carries the tags in force for it as `block`; the `##` lines are derived when writing.

Python:

```python
import ff

library = ff.open(["data"])
doc = ff.Inflection("nouns", data=("deu", "latn"), translation=("pol", "latn"))
entry = doc.add_entry("Hund", ff.Lemma("der Hund", tag="N m", translations=["pies"]))
entry.add_form("der Hund", block="sg", tag="nom")
entry.add_form("des Hundes", block="sg", tag="gen", notes=["genitive"])
entry.add_form("die Hunde", block="pl", tag="nom")
doc.write("data/nouns-inflection-pol-latn.ff", library, overwrite=True)

doc = ff.open(["data"]).inflection("nouns")
for entry in doc.entries:
    print(entry.id, entry.lemma.phrase, entry.lemma.tag)
    for form in entry.forms:
        print("  ", form.text, form.block, form.tag)
```

Rust:

```rust
use std::error::Error;
use std::fs;

use ff_core::catalog::Catalog;
use ff_core::model::{Body, DocType, Form, Header, InflectionEntry, LangScript, Lemma};
use ff_core::write::{LineEnding, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join("ff-doc-inflection");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;

    let form = |text: &str, block: &str, tag: &str| Form {
        text: text.into(),
        tag: Some(tag.into()),
        block_tags: block.into(), // the tags of the `##` line in force for this form
        transcription: None,
        notes: vec![],
        line: None,
    };
    let header = Header {
        document: "nouns".into(),
        doc_type: DocType::Inflection,
        description: None,
        data: LangScript { language: "deu".into(), script: "latn".into() },
        translation: None,
    };
    let body = Body::Inflection(vec![InflectionEntry {
        id: "Hund".into(),
        line: None,
        lemma: Some(Lemma {
            phrase: "der Hund".into(),
            tag: Some("N m".into()),
            transcription: None,
            translations: vec!["pies".into()],
            notes: vec![],
            line: None,
        }),
        blocks: vec![], // not used when writing: the `##` lines come from the forms
        forms: vec![
            form("der Hund", "sg", "nom"),
            form("des Hundes", "sg", "gen"),
            form("die Hunde", "pl", "nom"),
        ],
    }]);
    write_file(&dir.join("nouns.ff"), &header, &body, None, LineEnding::Lf, false)?;

    let catalog = Catalog::load(&[dir])?;
    for document in &catalog.documents {
        if let Body::Inflection(entries) = &document.body {
            for entry in entries {
                println!("{} ({} forms)", entry.id, entry.forms.len());
            }
        }
    }
    Ok(())
}
```

### Checking against your definitions

Pass the catalog that holds your definition and grammar files, and a document with an unknown tag or an undefined language is refused with the same diagnostics as `ff check`.

Python:

```python
import ff

library = ff.open(["data"])
doc = ff.Vocabulary("bad", data=("deu", "latn"), translation=("xxx", "latn"))
doc.add_section("a").add("der Tisch", grammar="N zz", translations=["stół"])

try:
    doc.write("data/bad-vocabulary.ff", library)
except ff.ValidationError as error:
    for diagnostic in error.errors:
        print(diagnostic)
```

Rust:

```rust
use std::error::Error;
use std::fs;

use ff_core::catalog::Catalog;
use ff_core::model::{Body, DocType, Header, LangScript, Section, VocabularyEntry};
use ff_core::write::{LineEnding, WriteError, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join("ff-doc-check");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("languages.ff"), "type: language\nitems:\n  - { code: deu, name: German }\n")?;
    let catalog = Catalog::load(&[dir.clone()])?;

    let header = Header {
        document: "bad".into(),
        doc_type: DocType::Vocabulary,
        description: None,
        data: LangScript { language: "deu".into(), script: "latn".into() },
        translation: Some(LangScript { language: "xxx".into(), script: "latn".into() }),
    };
    let body = Body::Vocabulary(vec![Section {
        id: "a".into(),
        line: None,
        items: vec![VocabularyEntry {
            phrase: "der Tisch".into(),
            grammar: None,
            transcription: None,
            translations: vec!["stół".into()],
            notes: vec![],
            line: None,
        }],
    }]);
    let path = dir.join("bad.ff");
    match write_file(&path, &header, &body, Some(&catalog), LineEnding::Lf, false) {
        Err(WriteError::Invalid { diagnostics }) => {
            for diagnostic in &diagnostics {
                println!("{diagnostic}");
            }
        }
        other => panic!("expected an invalid document, got {other:?}"),
    }
    assert!(!path.exists());
    Ok(())
}
```

## Line endings

`doc.save()` keeps the line ending of the file it replaces. For a new file, `write(..., line_ending="crlf")` in Python and `LineEnding::CrLf` in Rust write CRLF; the default is LF. (`ff` reads both; `*.ff` files are not converted by git.)

## Try a rewrite on your own files

To see what a canonical rewrite changes in a real file before you let a script save it, write the document to a new file and compare:

```sh
cargo run -p ff-core --example rewrite -- DATA_DIR TYPE DOCUMENT_ID /tmp/out.ff
diff ORIGINAL.ff /tmp/out.ff
```

`TYPE` is `vocabulary`, `model`, `text`, `dialog` or `inflection`. Comments and blank lines are the usual differences.

## Limits

- Documents are read and written whole; there is no partial update of a file.
- The Python package reads the data path from its argument or `PHRASEFORGE_PATH` only.
- Only Python 3.12 and macOS were tested; Windows and Termux builds of the Python package are untested (the `ff` binary has a Windows and Android CI draft that has never run).
- A language, script or grammar definition file cannot be written by the library yet.
