//! Writing `.ff` documents.
//!
//! The writer produces one canonical layout: the YAML header, a blank line, then every section as
//! an `=== id ===` line followed by its lines. A document is written only when it is valid: the
//! text is read back with the parser of `ff check` and must give the same document, no error
//! diagnostic, and no error from the code and grammar checks of `ff check` (against the catalog
//! when there is one). Comments and blank lines of a hand-written file are not part of the model,
//! so rewriting a file drops them.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::catalog::{Catalog, Document};
use crate::codes::code_diagnostics;
use crate::diag::{Diagnostic, Severity};
use serde_json::Value;

use crate::model::{Body, DialogItem, Header};
use crate::parse::header::{Parsed, ParsedFile, parse_text};

const NOT_REPRESENTABLE: &str = "not-representable";

/// The line ending of the written text. `*.ff` files are not converted by git (`-text`), and most
/// existing files use CRLF, so a rewrite should keep the ending of the file it replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnding {
    #[default]
    Lf,
    CrLf,
}

impl LineEnding {
    /// `CrLf` when `text` has a CRLF line ending anywhere, else `Lf`.
    pub fn detect(text: &str) -> Self {
        if text.contains("\r\n") {
            LineEnding::CrLf
        } else {
            LineEnding::Lf
        }
    }
}

/// A valid document as text, and the warnings that `ff check` would report for it. Line numbers
/// in the warnings are lines of `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub text: String,
    pub warnings: Vec<Diagnostic>,
}

#[derive(Debug)]
pub enum WriteError {
    /// The document is not valid; nothing was produced. Holds every diagnostic found (errors and
    /// warnings), ordered by line.
    Invalid {
        diagnostics: Vec<Diagnostic>,
    },
    /// The target file exists and overwriting was not asked for.
    Exists {
        path: PathBuf,
    },
    Io {
        path: PathBuf,
        error: io::Error,
    },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::Invalid { diagnostics } => {
                let errors = diagnostics
                    .iter()
                    .filter(|diagnostic| diagnostic.severity == Severity::Error)
                    .count();
                write!(f, "the document is not valid ({errors} errors)")?;
                for diagnostic in diagnostics {
                    write!(f, "\n  {diagnostic}")?;
                }
                Ok(())
            }
            WriteError::Exists { path } => write!(
                f,
                "{} already exists; overwriting was not asked for",
                path.display()
            ),
            WriteError::Io { path, error } => write!(f, "cannot write {}: {error}", path.display()),
        }
    }
}

impl std::error::Error for WriteError {}

/// Renders a document. `target` is the path the text is meant for: diagnostics carry it, and the
/// grammar and code checks run as `ff check` would run them for a file there. `catalog` supplies
/// the language and script definitions and the grammar files; without one, only the structure is
/// checked and the result carries the `no-definition-files` warnings.
///
/// The `blocks` of an inflection entry are not written from the model: the `##` lines are derived
/// from the `block_tags` of the forms, so a block without forms is dropped.
pub fn render(
    target: &Path,
    header: &Header,
    body: &Body,
    catalog: Option<&Catalog>,
    ending: LineEnding,
) -> Result<Rendered, WriteError> {
    if header.doc_type != body.doc_type() {
        return Err(invalid(vec![Diagnostic::error(
            target,
            None,
            "header-invalid",
            format!(
                "the body is a {} body but the header says `type: {}`",
                body.doc_type(),
                header.doc_type
            ),
        )]));
    }
    let text = canonical_text(target, header, body)?;
    let (parsed, mut diagnostics) = parse_text(target, &text);
    let Some(Parsed::Document(file)) = parsed else {
        diagnostics.push(Diagnostic::error(
            target,
            None,
            NOT_REPRESENTABLE,
            "the written text is not read back as a document",
        ));
        return Err(invalid(diagnostics));
    };
    diagnostics.extend(differences(target, header, body, &file));
    diagnostics.extend(catalog_diagnostics(target, file, catalog));
    diagnostics.sort_by_key(|diagnostic| diagnostic.line);
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        return Err(invalid(diagnostics));
    }
    Ok(Rendered {
        text: with_ending(&text, ending),
        warnings: diagnostics,
    })
}

/// Renders a document (see `render`) and writes it to `target`; the directory of `target` must
/// exist. Without `overwrite` an existing file is an error; with it the file is replaced through a
/// temporary file next to it, so a failure leaves the old file whole. Returns the warnings.
pub fn write_file(
    target: &Path,
    header: &Header,
    body: &Body,
    catalog: Option<&Catalog>,
    ending: LineEnding,
    overwrite: bool,
) -> Result<Vec<Diagnostic>, WriteError> {
    let rendered = render(target, header, body, catalog, ending)?;
    write_text(target, &rendered.text, overwrite)?;
    Ok(rendered.warnings)
}

fn invalid(mut diagnostics: Vec<Diagnostic>) -> WriteError {
    diagnostics.sort_by_key(|diagnostic| diagnostic.line);
    WriteError::Invalid { diagnostics }
}

fn io_error(path: &Path, error: io::Error) -> WriteError {
    WriteError::Io {
        path: path.to_path_buf(),
        error,
    }
}

fn write_text(target: &Path, text: &str, overwrite: bool) -> Result<(), WriteError> {
    if !overwrite {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)
            .map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => WriteError::Exists {
                    path: target.to_path_buf(),
                },
                _ => io_error(target, error),
            })?;
        return file
            .write_all(text.as_bytes())
            .map_err(|error| io_error(target, error));
    }
    let mut temporary = target.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    let result = fs::write(&temporary, text)
        .and_then(|()| fs::rename(&temporary, target))
        .map_err(|error| io_error(target, error));
    if result.is_err() {
        // Best effort: the error that matters is the one above.
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// The header, a blank line, and the sections, with LF line endings.
fn canonical_text(target: &Path, header: &Header, body: &Body) -> Result<String, WriteError> {
    let mut text = serde_norway::to_string(header).map_err(|error| {
        invalid(vec![Diagnostic::error(
            target,
            None,
            "header-invalid",
            error.to_string(),
        )])
    })?;
    if body.section_count() > 0 {
        text.push('\n');
    }
    text.push_str(&body_text(body));
    Ok(text)
}

fn fence(id: &str) -> String {
    format!("=== {id} ===\n")
}

fn body_text(body: &Body) -> String {
    let mut text = String::new();
    match body {
        Body::Vocabulary(sections) => {
            for section in sections {
                text.push_str(&fence(&section.id));
                for entry in &section.items {
                    let line = entry_line(
                        &entry.phrase,
                        entry.grammar.as_deref(),
                        entry.transcription.as_deref(),
                        &entry.translations,
                        &entry.notes,
                    );
                    text.push_str(&line);
                    text.push('\n');
                }
            }
        }
        Body::Model(sections) => {
            for section in sections {
                text.push_str(&fence(&section.id));
                for entry in &section.items {
                    let line = entry_line(
                        &entry.phrase,
                        None,
                        entry.transcription.as_deref(),
                        &entry.translations,
                        &entry.notes,
                    );
                    text.push_str(&line);
                    text.push('\n');
                }
            }
        }
        Body::Text(sections) => {
            for section in sections {
                text.push_str(&fence(&section.id));
                if let Some(title) = &section.text.title {
                    text.push_str(&format!("# {}\n", title.value));
                }
                for line in &section.text.lines {
                    text.push_str(&format!("{}\n", line.value));
                }
            }
        }
        Body::Dialog(sections) => {
            for section in sections {
                text.push_str(&fence(&section.id));
                if let Some(title) = &section.dialog.title {
                    text.push_str(&format!("# {}\n", title.value));
                }
                for item in &section.dialog.items {
                    push_dialog_item(&mut text, item);
                }
            }
        }
        Body::Inflection(entries) => {
            for entry in entries {
                text.push_str(&fence(&entry.id));
                if let Some(lemma) = &entry.lemma {
                    let line = entry_line(
                        &lemma.phrase,
                        lemma.tag.as_deref(),
                        lemma.transcription.as_deref(),
                        &lemma.translations,
                        &lemma.notes,
                    );
                    text.push_str(&line);
                    text.push('\n');
                }
                let mut active = "";
                for form in &entry.forms {
                    if form.block_tags != active {
                        active = &form.block_tags;
                        text.push_str(&format!("## {active}\n").replace("## \n", "##\n"));
                    }
                    text.push_str(&form_line(form));
                    text.push('\n');
                }
            }
        }
    }
    text
}

fn push_dialog_item(text: &mut String, item: &DialogItem) {
    match item {
        DialogItem::Narration(line) => text.push_str(&format!("{}\n", line.value)),
        DialogItem::Turn(turn) => {
            match &turn.speaker {
                Some(name) => text.push_str(&format!("@{name}:\n")),
                None => text.push_str("--:\n"),
            }
            for (index, paragraph) in turn.paragraphs.iter().enumerate() {
                if index > 0 {
                    text.push('\n');
                }
                for line in paragraph {
                    text.push_str(&format!("  {}\n", line.value));
                }
            }
        }
    }
}

/// `phrase {tag} [transcription] = tr1; tr2 (note1; note2)`; the ` = ` part is left out when
/// there are neither translations nor notes.
fn entry_line(
    phrase: &str,
    tag: Option<&str>,
    transcription: Option<&str>,
    translations: &[String],
    notes: &[String],
) -> String {
    let mut line = phrase.to_string();
    if let Some(tag) = tag {
        line.push_str(&format!(" {{{tag}}}"));
    }
    if let Some(transcription) = transcription {
        line.push_str(&format!(" [{transcription}]"));
    }
    if !translations.is_empty() || !notes.is_empty() {
        line.push_str(" = ");
        line.push_str(&translations.join("; "));
        if !notes.is_empty() {
            if !translations.is_empty() {
                line.push(' ');
            }
            line.push_str(&format!("({})", notes.join("; ")));
        }
    }
    line
}

/// `form {tag} [transcription] (note1; note2)`.
fn form_line(form: &crate::model::Form) -> String {
    let mut line = form.text.clone();
    if let Some(tag) = &form.tag {
        line.push_str(&format!(" {{{tag}}}"));
    }
    if let Some(transcription) = &form.transcription {
        line.push_str(&format!(" [{transcription}]"));
    }
    if !form.notes.is_empty() {
        line.push_str(&format!(" ({})", form.notes.join("; ")));
    }
    line
}

fn with_ending(text: &str, ending: LineEnding) -> String {
    match ending {
        LineEnding::Lf => text.to_string(),
        LineEnding::CrLf => text.replace('\n', "\r\n"),
    }
}

/// The sections of a body as JSON values; line numbers are in them under the key `line`.
fn section_values(body: &Body) -> Vec<Value> {
    match body.sections_to_json() {
        Value::Array(sections) => sections,
        _ => Vec::new(),
    }
}

/// `value` without the line numbers, and without what is derived when writing: the `blocks` of an
/// inflection entry.
fn content_of(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| key.as_str() != "line" && key.as_str() != "blocks")
                .map(|(key, inner)| (key.clone(), content_of(inner)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(content_of).collect()),
        other => other.clone(),
    }
}

fn line_of(value: &Value) -> Option<u32> {
    value
        .get("line")
        .and_then(Value::as_u64)
        .and_then(|line| u32::try_from(line).ok())
}

fn short(value: &Value) -> String {
    const LIMIT: usize = 240;
    let text = value.to_string();
    if text.chars().count() <= LIMIT {
        return text;
    }
    let cut: String = text.chars().take(LIMIT).collect();
    format!("{cut}...")
}

/// Everything in the document that the written text does not give back unchanged. Line numbers
/// are not compared: they belong to a file, not to the document.
fn differences(
    target: &Path,
    header: &Header,
    body: &Body,
    read_back: &ParsedFile,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    if read_back.header != *header {
        found.push(Diagnostic::error(
            target,
            Some(1),
            NOT_REPRESENTABLE,
            format!(
                "the header does not survive writing: it reads back as {:?}",
                read_back.header
            ),
        ));
    }
    let wanted = section_values(body);
    let got = section_values(&read_back.body);
    if wanted.len() != got.len() {
        found.push(Diagnostic::error(
            target,
            None,
            NOT_REPRESENTABLE,
            format!(
                "{} sections were given but {} read back",
                wanted.len(),
                got.len()
            ),
        ));
        return found;
    }
    for (wanted, got) in wanted.iter().zip(&got) {
        section_difference(target, wanted, got, &mut found);
    }
    found
}

fn section_difference(target: &Path, wanted: &Value, got: &Value, found: &mut Vec<Diagnostic>) {
    let wanted_content = content_of(wanted);
    let got_content = content_of(got);
    if wanted_content == got_content {
        return;
    }
    let id = |value: &Value| value.get("id").cloned().unwrap_or(Value::Null);
    if id(&wanted_content) != id(&got_content) {
        found.push(Diagnostic::error(
            target,
            line_of(got),
            NOT_REPRESENTABLE,
            format!(
                "section id {} reads back as {}",
                id(&wanted_content),
                id(&got_content)
            ),
        ));
        return;
    }
    let (Some(Value::Array(wanted_items)), Some(Value::Array(got_items))) =
        (wanted.get("items"), got.get("items"))
    else {
        found.push(Diagnostic::error(
            target,
            line_of(got),
            NOT_REPRESENTABLE,
            format!(
                "section {} does not survive writing: {} reads back as {}",
                id(&wanted_content),
                short(&wanted_content),
                short(&got_content)
            ),
        ));
        return;
    };
    if wanted_items.len() != got_items.len() {
        found.push(Diagnostic::error(
            target,
            line_of(got),
            NOT_REPRESENTABLE,
            format!(
                "section {} has {} entries but {} read back (an empty phrase or a phrase starting with // is not an entry)",
                id(&wanted_content),
                wanted_items.len(),
                got_items.len()
            ),
        ));
        return;
    }
    for (wanted_item, got_item) in wanted_items.iter().zip(got_items) {
        if content_of(wanted_item) != content_of(got_item) {
            found.push(Diagnostic::error(
                target,
                line_of(got_item),
                NOT_REPRESENTABLE,
                format!(
                    "entry {} does not survive writing: it reads back as {}",
                    short(&content_of(wanted_item)),
                    short(&content_of(got_item))
                ),
            ));
        }
    }
}

/// The diagnostics `ff check` gives the file for the language and script codes and the grammar
/// tags. The document is checked in a catalog that holds the definitions of `catalog` and the
/// document itself; what the checks say about the definition files is not about this document
/// and is left out.
fn catalog_diagnostics(
    target: &Path,
    file: ParsedFile,
    catalog: Option<&Catalog>,
) -> Vec<Diagnostic> {
    let mut checked = Catalog {
        file_count: 1,
        documents: vec![Document {
            path: target.to_path_buf(),
            header: file.header,
            header_lines: file.header_lines,
            body: file.body,
        }],
        languages: Vec::new(),
        scripts: Vec::new(),
        grammars: Vec::new(),
        diagnostics: Vec::new(),
    };
    if let Some(catalog) = catalog {
        checked.languages = catalog.languages.clone();
        checked.scripts = catalog.scripts.clone();
        checked.grammars = catalog.grammars.clone();
    }
    code_diagnostics(&checked, &[target.to_path_buf()])
        .into_iter()
        .filter(|diagnostic| diagnostic.path == target)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Dialog, DialogItem, DialogSection, DocType, Form, InflectionEntry, LangScript, Lemma,
        Located, ModelEntry, Section, Text, TextSection, Turn, VocabularyEntry,
    };

    fn target() -> PathBuf {
        PathBuf::from("out/demo.ff")
    }

    fn header(doc_type: DocType) -> Header {
        Header {
            document: "demo".into(),
            doc_type,
            description: Some("A demo".into()),
            data: LangScript {
                language: "deu".into(),
                script: "latn".into(),
            },
            translation: Some(LangScript {
                language: "pol".into(),
                script: "latn".into(),
            }),
        }
    }

    fn entry(phrase: &str, translations: &[&str]) -> VocabularyEntry {
        VocabularyEntry {
            phrase: phrase.into(),
            grammar: None,
            transcription: None,
            translations: translations.iter().map(|t| t.to_string()).collect(),
            notes: Vec::new(),
            line: None,
        }
    }

    fn section(id: &str, items: Vec<VocabularyEntry>) -> Section<VocabularyEntry> {
        Section {
            id: id.into(),
            line: None,
            items,
        }
    }

    fn vocabulary(sections: Vec<Section<VocabularyEntry>>) -> Body {
        Body::Vocabulary(sections)
    }

    fn render_body(doc_type: DocType, body: &Body) -> Result<Rendered, WriteError> {
        render(&target(), &header(doc_type), body, None, LineEnding::Lf)
    }

    fn render_vocabulary(sections: Vec<Section<VocabularyEntry>>) -> Result<Rendered, WriteError> {
        render_body(DocType::Vocabulary, &vocabulary(sections))
    }

    fn error_codes(result: Result<Rendered, WriteError>) -> Vec<&'static str> {
        match result {
            Err(WriteError::Invalid { diagnostics }) => diagnostics
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .map(|d| d.code)
                .collect(),
            other => panic!("expected an invalid document, got {other:?}"),
        }
    }

    fn located(value: &str) -> Located<String> {
        Located {
            value: value.into(),
            line: None,
        }
    }

    /// Writes `body`, reads the text back and writes that again: the two texts must be equal.
    fn assert_stable(doc_type: DocType, body: &Body) -> String {
        let first = render_body(doc_type, body).unwrap();
        let (parsed, _) = parse_text(&target(), &first.text);
        let Some(Parsed::Document(file)) = parsed else {
            panic!("not a document")
        };
        let second = render(&target(), &file.header, &file.body, None, LineEnding::Lf).unwrap();
        assert_eq!(first.text, second.text);
        first.text
    }

    const HEADER_TEXT: &str = "document: demo\ntype: TYPE\ndescription: A demo\ndata:\n  language: deu\n  script: latn\ntranslation:\n  language: pol\n  script: latn\n\n";

    fn with_header(doc_type: &str, body: &str) -> String {
        format!("{}{body}", HEADER_TEXT.replace("TYPE", doc_type))
    }

    #[test]
    fn writes_the_canonical_vocabulary_layout() {
        let full = VocabularyEntry {
            phrase: "der Hund".into(),
            grammar: Some("N m".into()),
            transcription: Some("hʊnt".into()),
            translations: vec!["pies".into(), "pieseł".into()],
            notes: vec!["animal".into(), "common".into()],
            line: None,
        };
        let rendered = render_vocabulary(vec![
            section("v01", vec![full, entry("die Katze", &["kot"])]),
            section("v02", vec![entry("lonely", &[])]),
        ])
        .unwrap();

        assert_eq!(
            rendered.text,
            with_header(
                "vocabulary",
                "=== v01 ===\nder Hund {N m} [hʊnt] = pies; pieseł (animal; common)\ndie Katze = kot\n=== v02 ===\nlonely\n"
            )
        );
        let codes: Vec<_> = rendered.warnings.iter().map(|w| (w.code, w.line)).collect();
        assert_eq!(
            codes,
            [
                ("no-definition-files", None),
                ("no-definition-files", None),
                ("vocab-no-translation", Some(15)),
            ]
        );
    }

    #[test]
    fn writes_the_canonical_model_layout() {
        let body = Body::Model(vec![Section {
            id: "m1".into(),
            line: None,
            items: vec![ModelEntry {
                phrase: "Ich habe ein Buch".into(),
                transcription: None,
                translations: vec!["Mam".into()],
                notes: vec!["pattern".into()],
                line: None,
            }],
        }]);

        let text = assert_stable(DocType::Model, &body);

        assert_eq!(
            text,
            with_header("model", "=== m1 ===\nIch habe ein Buch = Mam (pattern)\n")
        );
    }

    #[test]
    fn writes_the_canonical_text_layout() {
        let body = Body::Text(vec![
            TextSection {
                id: "t1".into(),
                line: None,
                text: Text {
                    title: Some(located("Title")),
                    lines: vec![located("First line."), located("// not a comment here")],
                },
            },
            TextSection {
                id: "t2".into(),
                line: None,
                text: Text {
                    title: None,
                    lines: vec![located("Untitled.")],
                },
            },
        ]);

        let text = assert_stable(DocType::Text, &body);

        assert_eq!(
            text,
            with_header(
                "text",
                "=== t1 ===\n# Title\nFirst line.\n// not a comment here\n=== t2 ===\nUntitled.\n"
            )
        );
    }

    #[test]
    fn writes_the_canonical_dialog_layout() {
        let turn = |speaker: Option<&str>, paragraphs: &[&[&str]]| {
            DialogItem::Turn(Turn {
                speaker: speaker.map(String::from),
                paragraphs: paragraphs
                    .iter()
                    .map(|p| p.iter().map(|l| located(l)).collect())
                    .collect(),
                line: None,
            })
        };
        let body = Body::Dialog(vec![DialogSection {
            id: "d1".into(),
            line: None,
            dialog: Dialog {
                title: Some(located("At the market")),
                items: vec![
                    DialogItem::Narration(located("They meet.")),
                    turn(
                        Some("Anna"),
                        &[&["Hallo!", "Wie geht's?"], &["Second paragraph."]],
                    ),
                    turn(None, &[&["Anonymous."]]),
                    DialogItem::Narration(located("The end.")),
                ],
            },
        }]);

        let text = assert_stable(DocType::Dialog, &body);

        assert_eq!(
            text,
            with_header(
                "dialog",
                "=== d1 ===\n# At the market\nThey meet.\n@Anna:\n  Hallo!\n  Wie geht's?\n\n  Second paragraph.\n--:\n  Anonymous.\nThe end.\n"
            )
        );
    }

    #[test]
    fn writes_the_canonical_inflection_layout_with_blocks_from_the_forms() {
        let form = |text: &str, tag: Option<&str>, block: &str| Form {
            text: text.into(),
            tag: tag.map(String::from),
            block_tags: block.into(),
            transcription: None,
            notes: Vec::new(),
            line: None,
        };
        let body = Body::Inflection(vec![InflectionEntry {
            id: "gehen".into(),
            line: None,
            lemma: Some(Lemma {
                phrase: "gehen".into(),
                tag: Some("V".into()),
                transcription: None,
                translations: vec!["iść".into()],
                notes: vec!["to go".into()],
                line: None,
            }),
            // Ignored when writing: the `##` lines come from the forms.
            blocks: Vec::new(),
            forms: vec![
                form("ich gehe", Some("1 sg"), "ind pres"),
                Form {
                    notes: vec!["rare".into()],
                    ..form("du gehst", Some("2 sg"), "ind pres")
                },
                form("ich ging", Some("1 sg"), "ind past"),
                form("wir gehen", Some("ind pres 1 pl"), ""),
            ],
        }]);

        let text = assert_stable(DocType::Inflection, &body);

        assert_eq!(
            text,
            with_header(
                "inflection",
                "=== gehen ===\ngehen {V} = iść (to go)\n## ind pres\nich gehe {1 sg}\ndu gehst {2 sg} (rare)\n## ind past\nich ging {1 sg}\n##\nwir gehen {ind pres 1 pl}\n"
            )
        );
    }

    #[test]
    fn notes_without_translations_are_written_after_the_separator() {
        let mut only_notes = entry("x", &[]);
        only_notes.notes = vec!["why".into()];

        assert!(
            render_vocabulary(vec![section("a", vec![only_notes])])
                .unwrap()
                .text
                .ends_with("x = (why)\n")
        );
    }

    #[test]
    fn what_is_written_reads_back_the_same_and_writing_again_changes_nothing() {
        // `a = b = c` puts a second `=` in the phrase: it is read as the separator.
        let bad = render_vocabulary(vec![section("a", vec![entry("a = b", &["c"])])]);
        assert_eq!(error_codes(bad), [NOT_REPRESENTABLE]);

        let good = vocabulary(vec![section(
            "a",
            vec![entry("p", &["t1", "t2"]), entry("q", &["u"])],
        )]);
        assert_stable(DocType::Vocabulary, &good);
    }

    #[test]
    fn crlf_is_applied_to_every_line_and_reads_back() {
        let rendered = render(
            &target(),
            &header(DocType::Vocabulary),
            &vocabulary(vec![section("a", vec![entry("p", &["t"])])]),
            None,
            LineEnding::CrLf,
        )
        .unwrap();

        assert_eq!(
            rendered.text.matches('\n').count(),
            rendered.text.matches("\r\n").count()
        );
        assert_eq!(LineEnding::detect(&rendered.text), LineEnding::CrLf);
        let (parsed, diagnostics) = parse_text(&target(), &rendered.text);
        assert!(parsed.is_some());
        assert!(diagnostics.iter().all(|d| d.severity == Severity::Warning));
    }

    #[test]
    fn entries_that_do_not_survive_writing_are_refused() {
        let cases = [
            entry(" padded", &["t"]),
            entry("// looks like a comment", &["t"]),
            entry("p", &["a; b"]),
            entry("p", &["t (x)"]),
            entry("multi\nline", &["t"]),
        ];
        for bad in cases {
            let label = format!("{bad:?}");
            let result = render_vocabulary(vec![section("a", vec![bad])]);
            assert!(matches!(result, Err(WriteError::Invalid { .. })), "{label}");
        }
    }

    #[test]
    fn text_dialog_and_inflection_content_that_does_not_survive_is_refused() {
        let text_starting_like_a_title = Body::Text(vec![TextSection {
            id: "t".into(),
            line: None,
            text: Text {
                title: None,
                lines: vec![located("# looks like a title")],
            },
        }]);
        let narration_like_a_turn = Body::Dialog(vec![DialogSection {
            id: "d".into(),
            line: None,
            dialog: Dialog {
                title: None,
                items: vec![DialogItem::Narration(located("@Anna:"))],
            },
        }]);
        let lemma_less = Body::Inflection(vec![InflectionEntry {
            id: "e".into(),
            line: None,
            lemma: None,
            blocks: Vec::new(),
            forms: Vec::new(),
        }]);

        for (doc_type, body) in [
            (DocType::Text, text_starting_like_a_title),
            (DocType::Dialog, narration_like_a_turn),
            (DocType::Inflection, lemma_less),
        ] {
            let result = render_body(doc_type, &body);
            assert!(
                matches!(result, Err(WriteError::Invalid { .. })),
                "{doc_type}"
            );
        }
    }

    #[test]
    fn unbalanced_brackets_and_duplicate_sections_are_errors() {
        assert_eq!(
            error_codes(render_vocabulary(vec![section(
                "a",
                vec![entry("p [x", &["t"])]
            )])),
            ["unbalanced-bracket", NOT_REPRESENTABLE]
        );
        assert_eq!(
            error_codes(render_vocabulary(vec![
                section("a", vec![]),
                section("a", vec![])
            ])),
            ["duplicate-section"]
        );
        for id in [" padded", "two\nlines"] {
            assert!(
                matches!(
                    render_vocabulary(vec![section(id, vec![])]),
                    Err(WriteError::Invalid { .. })
                ),
                "{id:?}"
            );
        }
    }

    #[test]
    fn a_header_of_another_type_is_refused() {
        let result = render_body(DocType::Text, &vocabulary(vec![]));

        assert_eq!(error_codes(result), ["header-invalid"]);
    }

    #[test]
    fn a_document_without_sections_is_only_the_header() {
        let rendered = render_vocabulary(vec![]).unwrap();

        assert!(rendered.text.ends_with("  script: latn\n"));
    }
}
