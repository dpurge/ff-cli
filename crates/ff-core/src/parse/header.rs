use std::collections::HashSet;
use std::path::Path;

use super::definition::{declared_kind, parse_definitions};
use super::dialog::parse_dialog_sections;
use super::grammar::{declares_grammar, parse_grammar};
use super::header_lines::scan_header_lines;
use super::inflection::parse_inflection;
use super::text::parse_text_sections;
use super::vocabulary::{parse_model, parse_vocabulary};
use crate::diag::Diagnostic;
use crate::grammar::GrammarDefinition;
use crate::model::{Body, Definition, DefinitionKind, DocType, Header, HeaderLines};

const FENCE_MARK: &str = "===";
const GRAMMAR_TYPE: &str = "grammar";
const BOM: char = '\u{feff}';

/// An `=== id ===` line and its 1-based line number in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionFence {
    pub id: String,
    pub line: u32,
}

/// The header of a `.ff` file and its parsed body.
#[derive(Debug, PartialEq, Eq)]
pub struct ParsedFile {
    pub header: Header,
    pub header_lines: HeaderLines,
    pub body: Body,
}

/// The valid items of a language or script definition file.
#[derive(Debug, PartialEq, Eq)]
pub struct DefinitionFile {
    pub kind: DefinitionKind,
    pub items: Vec<Definition>,
}

/// What a readable `.ff` file turned out to be.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    Document(ParsedFile),
    Definitions(DefinitionFile),
    Grammar(GrammarDefinition),
}

/// A line of a section with its 1-based line number in the file.
#[derive(Debug, PartialEq, Eq)]
pub struct RawLine<'a> {
    pub number: u32,
    pub text: &'a str,
}

/// A fence line and the lines after it, up to the next fence.
#[derive(Debug, PartialEq, Eq)]
pub struct RawSection<'a> {
    pub fence: SectionFence,
    pub lines: Vec<RawLine<'a>>,
}

/// The raw text before the first fence line, and every section after it.
#[derive(Debug, PartialEq, Eq)]
struct SplitFile<'a> {
    header_text: String,
    sections: Vec<RawSection<'a>>,
}

/// What the header says the file is.
enum HeaderKind {
    Document(Header),
    /// `type: language|script`, with the YAML value that was read from the header text.
    Definition(DefinitionKind, serde_norway::Value),
    /// `type: grammar`, with the YAML value that was read from the header text.
    Grammar(serde_norway::Value),
}

/// Why a header could not be turned into a `Header`.
enum HeaderError {
    UnknownType(String),
    Invalid { line: Option<u32>, message: String },
}

pub fn parse_text(path: &Path, text: &str) -> (Option<Parsed>, Vec<Diagnostic>) {
    let split = split_header(text);
    let mut diagnostics = duplicate_section_diagnostics(path, &split.sections);
    match parse_header(&split.header_text) {
        Ok(HeaderKind::Document(header)) => {
            let (body, body_diagnostics) = parse_body(path, header.doc_type, &split.sections);
            diagnostics.extend(body_diagnostics);
            let header_lines = scan_header_lines(&split.header_text);
            let parsed = ParsedFile {
                header,
                header_lines,
                body,
            };
            (Some(Parsed::Document(parsed)), diagnostics)
        }
        Ok(HeaderKind::Definition(kind, value)) => {
            let (items, definition_diagnostics) =
                parse_definitions(path, &value, &split.header_text);
            diagnostics.extend(definition_diagnostics);
            (
                Some(Parsed::Definitions(DefinitionFile { kind, items })),
                diagnostics,
            )
        }
        Ok(HeaderKind::Grammar(value)) => {
            let (grammar, grammar_diagnostics) = parse_grammar(path, &value, &split.header_text);
            diagnostics.extend(grammar_diagnostics);
            (grammar.map(Parsed::Grammar), diagnostics)
        }
        Err(error) => {
            diagnostics.insert(0, header_diagnostic(path, error, &split.header_text));
            (None, diagnostics)
        }
    }
}

/// `parse_text` for tests that only deal with documents.
#[cfg(test)]
pub fn parse_document(path: &Path, text: &str) -> (Option<ParsedFile>, Vec<Diagnostic>) {
    let (parsed, diagnostics) = parse_text(path, text);
    let document = parsed.map(|parsed| match parsed {
        Parsed::Document(document) => document,
        Parsed::Definitions(_) | Parsed::Grammar(_) => {
            panic!("expected a document, got a definition file")
        }
    });
    (document, diagnostics)
}

fn parse_body(path: &Path, doc_type: DocType, sections: &[RawSection]) -> (Body, Vec<Diagnostic>) {
    match doc_type {
        DocType::Vocabulary => {
            let (parsed, diagnostics) = parse_vocabulary(path, sections);
            (Body::Vocabulary(parsed), diagnostics)
        }
        DocType::Model => {
            let (parsed, diagnostics) = parse_model(path, sections);
            (Body::Model(parsed), diagnostics)
        }
        DocType::Text => (Body::Text(parse_text_sections(sections)), Vec::new()),
        DocType::Dialog => (Body::Dialog(parse_dialog_sections(sections)), Vec::new()),
        DocType::Inflection => {
            let (entries, diagnostics) = parse_inflection(path, sections);
            (Body::Inflection(entries), diagnostics)
        }
    }
}

fn parse_header(header_text: &str) -> Result<HeaderKind, HeaderError> {
    let value: serde_norway::Value = serde_norway::from_str(header_text).map_err(invalid)?;
    if let Some(kind) = value.get("type").and_then(serde_norway::Value::as_str) {
        if kind == GRAMMAR_TYPE {
            return Ok(HeaderKind::Grammar(value));
        }
        if let Some(definition_kind) = DefinitionKind::from_type(kind) {
            return Ok(HeaderKind::Definition(definition_kind, value));
        }
        if serde_norway::from_value::<DocType>(kind.into()).is_err() {
            return Err(HeaderError::UnknownType(kind.to_string()));
        }
    }
    // Parsed again from text (not from the value) because only that error carries a location.
    serde_norway::from_str(header_text)
        .map(HeaderKind::Document)
        .map_err(invalid)
}

fn invalid(error: serde_norway::Error) -> HeaderError {
    HeaderError::Invalid {
        line: error
            .location()
            .and_then(|location| u32::try_from(location.line()).ok()),
        message: error.to_string(),
    }
}

/// A definition file whose YAML cannot be read is still reported as a definition file.
fn header_diagnostic(path: &Path, error: HeaderError, header_text: &str) -> Diagnostic {
    match error {
        HeaderError::Invalid { line, message } => {
            let code = if declared_kind(header_text).is_some() || declares_grammar(header_text) {
                "definition-invalid"
            } else {
                "header-invalid"
            };
            Diagnostic::error(path, line, code, message)
        }
        HeaderError::UnknownType(kind) => Diagnostic::error(
            path,
            None,
            "unknown-type",
            format!("unknown document type \"{kind}\""),
        ),
    }
}

fn duplicate_section_diagnostics(path: &Path, sections: &[RawSection]) -> Vec<Diagnostic> {
    let mut seen = HashSet::new();
    sections
        .iter()
        .map(|section| &section.fence)
        .filter(|fence| !seen.insert(fence.id.as_str()))
        .map(|fence| {
            Diagnostic::error(
                path,
                Some(fence.line),
                "duplicate-section",
                format!("section \"{}\" appears more than once", fence.id),
            )
        })
        .collect()
}

fn split_header(text: &str) -> SplitFile<'_> {
    let text = text.strip_prefix(BOM).unwrap_or(text);
    let mut header_lines = Vec::new();
    let mut sections: Vec<RawSection> = Vec::new();
    // `lines()` also removes the `\r` of CRLF endings.
    for (index, line) in text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        if is_fence(line) {
            let fence = SectionFence {
                id: fence_id(line),
                line: number,
            };
            sections.push(RawSection {
                fence,
                lines: Vec::new(),
            });
        } else if let Some(section) = sections.last_mut() {
            section.lines.push(RawLine { number, text: line });
        } else {
            header_lines.push(line);
        }
    }
    SplitFile {
        header_text: header_lines.join("\n"),
        sections,
    }
}

fn fence_id(line: &str) -> String {
    line.trim()
        .trim_start_matches('=')
        .trim_end_matches('=')
        .trim()
        .to_string()
}

fn is_fence(line: &str) -> bool {
    let line = line.trim();
    line.len() >= 2 * FENCE_MARK.len() && line.starts_with(FENCE_MARK) && line.ends_with(FENCE_MARK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LangScript, Section, VocabularyEntry};

    const HEADER: &str =
        "document: demo\ntype: vocabulary\ndata:\n  language: heb\n  script: hebr\n";

    fn lang_script(language: &str, script: &str) -> LangScript {
        LangScript {
            language: language.into(),
            script: script.into(),
        }
    }

    fn parse(text: &str) -> (Option<ParsedFile>, Vec<Diagnostic>) {
        parse_document(Path::new("demo.ff"), text)
    }

    fn parse_any(text: &str) -> (Option<Parsed>, Vec<Diagnostic>) {
        parse_text(Path::new("defs.ff"), text)
    }

    fn vocabulary_sections(parsed: ParsedFile) -> Vec<Section<VocabularyEntry>> {
        match parsed.body {
            Body::Vocabulary(sections) => sections,
            other => panic!("expected a vocabulary body, got {other:?}"),
        }
    }

    fn rendered(diagnostics: &[Diagnostic]) -> Vec<String> {
        diagnostics.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn parses_lf_file_and_collects_sections() {
        let text = format!("{HEADER}\n=== a01 ===\nx = y\n=== a02 ===\nz = w\n");
        let (parsed, diagnostics) = parse(&text);
        let parsed = parsed.unwrap();
        assert!(diagnostics.is_empty());
        assert_eq!(parsed.body.section_count(), 2);
        assert_eq!(parsed.header.document, "demo");
        assert_eq!(parsed.header.doc_type, DocType::Vocabulary);
        assert_eq!(parsed.header.data, lang_script("heb", "hebr"));
        assert_eq!(parsed.header.translation, None);
        assert_eq!(parsed.header.description, None);
        let sections = vocabulary_sections(parsed);
        assert_eq!(sections[1].id, "a02");
        assert_eq!(sections[1].line, Some(9));
        assert_eq!(sections[1].items[0].phrase, "z");
        assert_eq!(sections[1].items[0].line, Some(10));
    }

    #[test]
    fn parses_crlf_file() {
        let text = format!(
            "{HEADER}translation:\n  language: eng\n  script: latn\n\n=== a01 ===\nx = y\n"
        )
        .replace('\n', "\r\n");
        let parsed = parse(&text).0.unwrap();
        assert_eq!(parsed.header.translation, Some(lang_script("eng", "latn")));
        let sections = vocabulary_sections(parsed);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].line, Some(10));
        assert_eq!(sections[0].items[0].line, Some(11));
        assert_eq!(sections[0].items[0].translations, ["y"]);
    }

    #[test]
    fn strips_bom() {
        let text = format!("\u{feff}{HEADER}=== a01 ===\n");
        assert_eq!(parse(&text).0.unwrap().header.document, "demo");
    }

    #[test]
    fn bom_does_not_shift_error_lines() {
        let text = "\u{feff}document: demo\ntype: vocabulary\ndata: [open\n=== a ===\n";
        let (_, diagnostics) = parse(text);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "header-invalid");
        assert_eq!(diagnostics[0].line, Some(4));
    }

    #[test]
    fn file_without_fence_line_is_all_header_with_no_sections() {
        let (parsed, diagnostics) = parse(HEADER);
        assert_eq!(parsed.unwrap().body.section_count(), 0);
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn counts_a_trailing_fence_with_no_body() {
        let parsed = parse(&format!("{HEADER}=== a01 ===")).0.unwrap();
        assert_eq!(parsed.body.section_count(), 1);
    }

    #[test]
    fn fence_may_be_indented_or_padded() {
        let split = split_header("a: 1\n  ===x===  \n");
        assert_eq!(split.header_text, "a: 1");
        assert_eq!(
            split.sections,
            [RawSection {
                fence: SectionFence {
                    id: "x".into(),
                    line: 2
                },
                lines: vec![]
            }]
        );
    }

    #[test]
    fn body_equals_signs_inside_a_line_are_not_fences() {
        let split = split_header("a: 1\n=== s ===\nx === y\n");
        assert_eq!(split.sections.len(), 1);
    }

    #[test]
    fn missing_field_is_header_invalid_naming_the_field() {
        let (parsed, diagnostics) = parse("document: demo\ntype: text\n=== a ===\n");
        assert!(parsed.is_none());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "header-invalid");
        assert!(
            diagnostics[0].message.contains("data"),
            "{}",
            diagnostics[0]
        );
    }

    #[test]
    fn missing_type_is_header_invalid() {
        let (_, diagnostics) = parse("document: demo\ndata:\n  language: a\n  script: b\n");
        assert_eq!(diagnostics[0].code, "header-invalid");
        assert!(
            diagnostics[0].message.contains("type"),
            "{}",
            diagnostics[0]
        );
    }

    #[test]
    fn unknown_type_is_reported_with_its_value() {
        let (parsed, diagnostics) = parse(&HEADER.replace("vocabulary", "poem"));
        assert!(parsed.is_none());
        assert_eq!(
            rendered(&diagnostics),
            ["demo.ff: error[unknown-type]: unknown document type \"poem\""]
        );
    }

    #[test]
    fn definition_files_give_their_items_and_are_not_documents() {
        for kind in DefinitionKind::ALL {
            let text = format!("type: {kind}\nitems:\n  - {{code: a, name: B}}\n");
            let (parsed, diagnostics) = parse_any(&text);
            assert!(diagnostics.is_empty(), "{kind}: {diagnostics:?}");
            let Some(Parsed::Definitions(file)) = parsed else {
                panic!("{kind}: expected a definition file");
            };
            assert_eq!(file.kind, kind);
            assert_eq!(file.items.len(), 1);
            assert_eq!(file.items[0].code, "a");
            assert_eq!(file.items[0].origin.line, 3);
        }
    }

    #[test]
    fn definition_file_with_bom_and_crlf_keeps_real_lines() {
        let text = "\u{feff}type: language\r\nitems:\r\n  - code: a\r\n    name: A\r\n  - code: b\r\n    name: B\r\n";
        let (parsed, diagnostics) = parse_any(text);
        assert!(diagnostics.is_empty());
        let Some(Parsed::Definitions(file)) = parsed else {
            panic!("expected a definition file");
        };
        let lines: Vec<u32> = file.items.iter().map(|d| d.origin.line).collect();
        assert_eq!(lines, [3, 5]);
    }

    #[test]
    fn definition_file_problems_are_definition_invalid_and_parsing_goes_on() {
        let (parsed, diagnostics) =
            parse_any("type: script\nitems:\n  - code: a\n  - code: b\n    name: B\n");
        assert_eq!(
            rendered(&diagnostics),
            ["defs.ff:3: error[definition-invalid]: item has a missing or empty `name`"]
        );
        let Some(Parsed::Definitions(file)) = parsed else {
            panic!("expected a definition file");
        };
        assert_eq!(file.items.len(), 1);
    }

    #[test]
    fn definition_file_with_invalid_yaml_is_definition_invalid_at_the_yaml_line() {
        let (parsed, diagnostics) = parse_any("type: language\nitems: [oops\n\n");
        assert!(parsed.is_none());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "definition-invalid");
        assert!(diagnostics[0].line.is_some());
    }

    #[test]
    fn header_lines_of_a_document_are_scanned_with_bom_and_crlf() {
        let text =
            format!("\u{feff}{HEADER}translation:\n  language: eng\n  script: latn\n=== a ===\n")
                .replace('\n', "\r\n");
        let parsed = parse(&text).0.unwrap();
        assert_eq!(parsed.header_lines.data.language, Some(4));
        assert_eq!(parsed.header_lines.data.script, Some(5));
        assert_eq!(parsed.header_lines.translation.language, Some(7));
        assert_eq!(parsed.header_lines.translation.script, Some(8));
    }

    #[test]
    fn header_that_is_not_a_mapping_is_header_invalid() {
        let (parsed, diagnostics) = parse("- just\n- a list\n=== a ===\n");
        assert!(parsed.is_none());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "header-invalid");
    }

    #[test]
    fn empty_file_is_header_invalid() {
        let (_, diagnostics) = parse("");
        assert_eq!(diagnostics[0].code, "header-invalid");
    }

    #[test]
    fn yaml_syntax_error_carries_the_file_line() {
        let (_, diagnostics) = parse("document: demo\ntype: text\ndata: [open\n\n=== a ===\n");
        assert_eq!(diagnostics[0].code, "header-invalid");
        assert_eq!(diagnostics[0].line, Some(4));
    }

    #[test]
    fn duplicate_section_is_reported_at_the_second_occurrence() {
        let text = format!("{HEADER}=== a ===\n=== b ===\n=== a ===\n=== a ===\n");
        let (parsed, diagnostics) = parse(&text);
        assert_eq!(parsed.unwrap().body.section_count(), 4);
        assert_eq!(
            rendered(&diagnostics),
            [
                "demo.ff:8: error[duplicate-section]: section \"a\" appears more than once",
                "demo.ff:9: error[duplicate-section]: section \"a\" appears more than once",
            ]
        );
    }

    #[test]
    fn duplicate_sections_are_reported_even_when_the_header_is_bad() {
        let text = "type: poem\n=== a ===\n=== a ===\n";
        let (_, diagnostics) = parse(text);
        let codes: Vec<_> = diagnostics.iter().map(|d| d.code).collect();
        assert_eq!(codes, ["unknown-type", "duplicate-section"]);
    }
}
