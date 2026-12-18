//! Line parser shared by vocabulary and model bodies.
//!
//! A vocabulary line is `phrase {grammar} [transcription] = tr1; tr2 (notes)`; a model line is
//! the same without `{grammar}`. A line without `=` is kept as an entry with no translations.

use std::fmt;
use std::path::Path;

use super::header::RawSection;
use crate::diag::Diagnostic;
use crate::model::{ModelEntry, Section, VocabularyEntry};

const TRANSLATION_SEPARATOR: char = '=';
const TRANSLATION_DELIMITER: char = ';';
const NOTES_OPEN: char = '(';
const NOTES_CLOSE: char = ')';
const COMMENT_MARK: &str = "//";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Vocabulary,
    Model,
}

/// A bracket pair that must be balanced in the part of a line before `=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Brackets {
    Braces,
    Square,
}

impl Brackets {
    fn open_close(self) -> (char, char) {
        match self {
            Brackets::Braces => ('{', '}'),
            Brackets::Square => ('[', ']'),
        }
    }
}

impl fmt::Display for Brackets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (open, close) = self.open_close();
        write!(f, "{open}{close}")
    }
}

/// The parts of one body line, before they are turned into a vocabulary or model entry.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct BodyLine {
    pub(super) phrase: String,
    pub(super) grammar: Option<String>,
    pub(super) transcription: Option<String>,
    pub(super) translations: Vec<String>,
    pub(super) notes: Vec<String>,
    pub(super) has_separator: bool,
    unbalanced: Vec<Brackets>,
}

pub fn parse_vocabulary(
    path: &Path,
    sections: &[RawSection],
) -> (Vec<Section<VocabularyEntry>>, Vec<Diagnostic>) {
    parse_sections(path, sections, LineKind::Vocabulary, |line, number| {
        VocabularyEntry {
            phrase: line.phrase,
            grammar: line.grammar,
            transcription: line.transcription,
            translations: line.translations,
            notes: line.notes,
            line: Some(number),
        }
    })
}

pub fn parse_model(
    path: &Path,
    sections: &[RawSection],
) -> (Vec<Section<ModelEntry>>, Vec<Diagnostic>) {
    parse_sections(path, sections, LineKind::Model, |line, number| ModelEntry {
        phrase: line.phrase,
        transcription: line.transcription,
        translations: line.translations,
        notes: line.notes,
        line: Some(number),
    })
}

fn parse_sections<T>(
    path: &Path,
    sections: &[RawSection],
    kind: LineKind,
    build_entry: impl Fn(BodyLine, u32) -> T,
) -> (Vec<Section<T>>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let mut parsed_sections = Vec::new();
    for section in sections {
        let mut items = Vec::new();
        for raw in section
            .lines
            .iter()
            .filter(|raw| !raw.text.trim().is_empty() && !is_comment(raw.text))
        {
            let text = raw.text.trim();
            let line = parse_line(text);
            diagnostics.extend(line_diagnostics(path, raw.number, text, &line, kind));
            items.push(build_entry(line, raw.number));
        }
        parsed_sections.push(Section {
            id: section.fence.id.clone(),
            line: Some(section.fence.line),
            items,
        });
    }
    (parsed_sections, diagnostics)
}

/// A whole line whose first non-blank characters are `//`. A fence line always starts with `===`,
/// so a commented `=== id ===` is never a section start and stays in the section above it.
pub(super) fn is_comment(text: &str) -> bool {
    text.trim_start().starts_with(COMMENT_MARK)
}

/// `text` must be trimmed and non-empty.
pub(super) fn parse_line(text: &str) -> BodyLine {
    let (left, right) = match find_separator(text) {
        Some(index) => (
            &text[..index],
            Some(&text[index + TRANSLATION_SEPARATOR.len_utf8()..]),
        ),
        None => (text, None),
    };
    let unbalanced = [Brackets::Braces, Brackets::Square]
        .into_iter()
        .filter(|&brackets| !is_balanced(left, brackets))
        .collect();
    let (rest, transcription) = split_last_group(left.trim(), Brackets::Square);
    let (rest, grammar) = split_last_group(rest, Brackets::Braces);
    let (translations, notes) = right.map_or_else(Default::default, split_notes);
    BodyLine {
        phrase: rest.trim().to_string(),
        grammar: grammar.filter(|tag| !tag.is_empty()),
        transcription,
        translations,
        notes,
        has_separator: right.is_some(),
        unbalanced,
    }
}

/// Byte index of the first `=` outside every `[...]` and `{...}`. A stray closing bracket does
/// not take the depth below zero, so it cannot hide a later separator.
fn find_separator(text: &str) -> Option<usize> {
    let mut square_depth = 0_u32;
    let mut brace_depth = 0_u32;
    for (index, character) in text.char_indices() {
        match character {
            '[' => square_depth += 1,
            ']' => square_depth = square_depth.saturating_sub(1),
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            TRANSLATION_SEPARATOR if square_depth == 0 && brace_depth == 0 => return Some(index),
            _ => {}
        }
    }
    None
}

/// When `text` ends with the closing bracket, returns the text before the last opening bracket
/// and the trimmed text between them. Otherwise `text` is returned unchanged.
fn split_last_group(text: &str, brackets: Brackets) -> (&str, Option<String>) {
    let (open, close) = brackets.open_close();
    let Some(without_close) = text.strip_suffix(close) else {
        return (text, None);
    };
    match without_close.rfind(open) {
        Some(start) => {
            let inside = &without_close[start + open.len_utf8()..];
            (
                without_close[..start].trim_end(),
                Some(inside.trim().to_string()),
            )
        }
        None => (text, None),
    }
}

fn is_balanced(text: &str, brackets: Brackets) -> bool {
    let (open, close) = brackets.open_close();
    let mut depth = 0_u32;
    for character in text.chars() {
        if character == open {
            depth += 1;
        } else if character == close {
            match depth.checked_sub(1) {
                Some(lower) => depth = lower,
                None => return false,
            }
        }
    }
    depth == 0
}

/// Splits the text after `=` into translations and notes. When the trimmed text ends with `)`
/// and holds a `(`, the last `(` starts the notes, which run to the final `)`; both parts are
/// split on `;` and empty pieces are dropped. A `)` with no `(` means no notes.
fn split_notes(text: &str) -> (Vec<String>, Vec<String>) {
    let text = text.trim();
    let notes_start = text
        .strip_suffix(NOTES_CLOSE)
        .and_then(|without_close| without_close.rfind(NOTES_OPEN));
    match notes_start {
        Some(start) => {
            let notes = &text[start + NOTES_OPEN.len_utf8()..text.len() - NOTES_CLOSE.len_utf8()];
            (split_pieces(&text[..start]), split_pieces(notes))
        }
        None => (split_pieces(text), Vec::new()),
    }
}

pub(super) fn split_pieces(text: &str) -> Vec<String> {
    text.split(TRANSLATION_DELIMITER)
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .map(String::from)
        .collect()
}

/// One `unbalanced-bracket` error per bracket pair that is not balanced before the `=`.
pub(super) fn unbalanced_diagnostics(
    path: &Path,
    number: u32,
    text: &str,
    line: &BodyLine,
) -> Vec<Diagnostic> {
    line.unbalanced
        .iter()
        .map(|brackets| {
            Diagnostic::error(
                path,
                Some(number),
                "unbalanced-bracket",
                format!("unbalanced {brackets} in \"{text}\""),
            )
        })
        .collect()
}

fn line_diagnostics(
    path: &Path,
    number: u32,
    text: &str,
    line: &BodyLine,
    kind: LineKind,
) -> Vec<Diagnostic> {
    let mut diagnostics = unbalanced_diagnostics(path, number, text, line);
    if kind == LineKind::Model && line.grammar.is_some() {
        diagnostics.push(Diagnostic::warning(
            path,
            Some(number),
            "model-grammar-tag",
            format!("model line \"{text}\" has a {{grammar}} tag, which models do not take"),
        ));
    }
    if !line.has_separator {
        diagnostics.push(Diagnostic::warning(
            path,
            Some(number),
            "vocab-no-translation",
            no_translation_message(text, kind),
        ));
    }
    diagnostics
}

fn no_translation_message(text: &str, kind: LineKind) -> String {
    match kind {
        LineKind::Vocabulary => format!("\"{text}\" has no \" = translation\""),
        LineKind::Model => format!("model line \"{text}\" has no \" = translation\""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Body;
    use crate::parse::header::{RawLine, SectionFence, parse_document};

    /// Expected parts of one parsed line.
    struct Case {
        input: &'static str,
        phrase: &'static str,
        grammar: Option<&'static str>,
        transcription: Option<&'static str>,
        translations: &'static [&'static str],
        notes: &'static [&'static str],
        has_separator: bool,
        unbalanced: &'static [Brackets],
    }

    const PLAIN: Case = Case {
        input: "",
        phrase: "",
        grammar: None,
        transcription: None,
        translations: &[],
        notes: &[],
        has_separator: true,
        unbalanced: &[],
    };

    fn own(value: Option<&str>) -> Option<String> {
        value.map(String::from)
    }

    #[test]
    fn parses_each_line_shape() {
        let cases = [
            Case {
                input: "hello = cześć",
                phrase: "hello",
                translations: &["cześć"],
                ..PLAIN
            },
            Case {
                input: "run = biegać; run = uciekać",
                phrase: "run",
                translations: &["biegać", "run = uciekać"],
                ..PLAIN
            },
            Case {
                input: "dog {n} = pies",
                phrase: "dog",
                grammar: Some("n"),
                translations: &["pies"],
                ..PLAIN
            },
            Case {
                input: "你好 [nǐ hǎo] = hello",
                phrase: "你好",
                transcription: Some("nǐ hǎo"),
                translations: &["hello"],
                ..PLAIN
            },
            Case {
                input: "你好 {interj} [nǐ hǎo] = hello; hi (greeting)",
                phrase: "你好",
                grammar: Some("interj"),
                transcription: Some("nǐ hǎo"),
                translations: &["hello", "hi"],
                notes: &["greeting"],
                ..PLAIN
            },
            Case {
                input: "们 [-men]",
                phrase: "们",
                transcription: Some("-men"),
                has_separator: false,
                ..PLAIN
            },
            Case {
                input: "giả : to pay [=trả]",
                phrase: "giả : to pay",
                transcription: Some("=trả"),
                has_separator: false,
                ..PLAIN
            },
            Case {
                input: "a {=x} = b",
                phrase: "a",
                grammar: Some("=x"),
                translations: &["b"],
                ..PLAIN
            },
            Case {
                input: "hiệu : store [ = sklep",
                phrase: "hiệu : store [ = sklep",
                has_separator: false,
                unbalanced: &[Brackets::Square],
                ..PLAIN
            },
            Case {
                input: "respecto a} = szacunek",
                phrase: "respecto a}",
                translations: &["szacunek"],
                unbalanced: &[Brackets::Braces],
                ..PLAIN
            },
            Case {
                input: "的 [de] = of",
                phrase: "的",
                transcription: Some("de"),
                translations: &["of"],
                ..PLAIN
            },
            Case {
                input: "a = b = c; d",
                phrase: "a",
                translations: &["b = c", "d"],
                ..PLAIN
            },
            Case {
                input: "的 [de] = of; ~'s (possessive particle)",
                phrase: "的",
                transcription: Some("de"),
                translations: &["of", "~'s"],
                notes: &["possessive particle"],
                ..PLAIN
            },
            Case {
                input: "a = b (x; y ; ) ",
                phrase: "a",
                translations: &["b"],
                notes: &["x", "y"],
                ..PLAIN
            },
            Case {
                input: "a = b (c) (d)",
                phrase: "a",
                translations: &["b (c)"],
                notes: &["d"],
                ..PLAIN
            },
            Case {
                input: "的 [de] = (used after an attribute)",
                phrase: "的",
                transcription: Some("de"),
                notes: &["used after an attribute"],
                ..PLAIN
            },
            Case {
                input: "a = b ()",
                phrase: "a",
                translations: &["b"],
                ..PLAIN
            },
            Case {
                input: "a = b (c",
                phrase: "a",
                translations: &["b (c"],
                ..PLAIN
            },
            Case {
                input: "a = b c)",
                phrase: "a",
                translations: &["b c)"],
                ..PLAIN
            },
            Case {
                input: "a {} = b",
                phrase: "a",
                translations: &["b"],
                ..PLAIN
            },
            Case {
                input: "a {  } [] = b",
                phrase: "a",
                transcription: Some(""),
                translations: &["b"],
                ..PLAIN
            },
            Case {
                input: "a = x;;y; ;",
                phrase: "a",
                translations: &["x", "y"],
                ..PLAIN
            },
            Case {
                input: "a {n = b",
                phrase: "a {n = b",
                has_separator: false,
                unbalanced: &[Brackets::Braces],
                ..PLAIN
            },
            Case {
                input: "a [x = b",
                phrase: "a [x = b",
                has_separator: false,
                unbalanced: &[Brackets::Square],
                ..PLAIN
            },
            Case {
                input: "a x] = b",
                phrase: "a x]",
                translations: &["b"],
                unbalanced: &[Brackets::Square],
                ..PLAIN
            },
            Case {
                input: "a {n [x = b",
                phrase: "a {n [x = b",
                has_separator: false,
                unbalanced: &[Brackets::Braces, Brackets::Square],
                ..PLAIN
            },
        ];
        for case in cases {
            let expected = BodyLine {
                phrase: case.phrase.into(),
                grammar: own(case.grammar),
                transcription: own(case.transcription),
                translations: case.translations.iter().map(ToString::to_string).collect(),
                notes: case.notes.iter().map(ToString::to_string).collect(),
                has_separator: case.has_separator,
                unbalanced: case.unbalanced.to_vec(),
            };
            assert_eq!(parse_line(case.input), expected, "input: {}", case.input);
        }
    }

    #[test]
    fn unbalanced_brackets_after_the_separator_are_not_checked() {
        let line = parse_line("a = b (see [c)");
        assert_eq!(line.unbalanced, []);
        assert_eq!(line.translations, ["b"]);
        assert_eq!(line.notes, ["see [c"]);
    }

    fn sections<'a>(lines: &[(u32, &'a str)]) -> Vec<RawSection<'a>> {
        vec![RawSection {
            fence: SectionFence {
                id: "s1".into(),
                line: 1,
            },
            lines: lines
                .iter()
                .map(|&(number, text)| RawLine { number, text })
                .collect(),
        }]
    }

    fn rendered(diagnostics: &[Diagnostic]) -> Vec<String> {
        diagnostics.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn vocabulary_entries_carry_their_file_line_and_blank_lines_are_skipped() {
        let raw = sections(&[(2, ""), (3, "a {n} [x] = b"), (4, "   "), (5, "c")]);
        let (parsed, diagnostics) = parse_vocabulary(Path::new("v.ff"), &raw);
        let entries = &parsed[0].items;
        assert_eq!(parsed[0].id, "s1");
        assert_eq!(
            entries.iter().map(|entry| entry.line).collect::<Vec<_>>(),
            [Some(3), Some(5)]
        );
        assert_eq!(entries[0].grammar.as_deref(), Some("n"));
        assert_eq!(entries[1].translations, Vec::<String>::new());
        assert_eq!(
            rendered(&diagnostics),
            ["v.ff:5: warning[vocab-no-translation]: \"c\" has no \" = translation\""]
        );
    }

    #[test]
    fn comment_lines_are_skipped_without_validation_and_keep_real_line_numbers() {
        let raw = sections(&[
            (2, "// {unbalanced [too"),
            (3, "   // indented"),
            (4, "a = b"),
            (5, "//=== x ==="),
            (6, "c"),
            (7, "// done\r"),
        ]);
        let (parsed, diagnostics) = parse_vocabulary(Path::new("v.ff"), &raw);
        let lines: Vec<_> = parsed[0].items.iter().map(|entry| entry.line).collect();
        assert_eq!(lines, [Some(4), Some(6)]);
        assert_eq!(
            rendered(&diagnostics),
            ["v.ff:6: warning[vocab-no-translation]: \"c\" has no \" = translation\""]
        );
    }

    #[test]
    fn double_slash_inside_a_line_stays_text() {
        let raw = sections(&[(2, "see http://x.y = a // b")]);
        let (parsed, diagnostics) = parse_vocabulary(Path::new("v.ff"), &raw);
        assert!(diagnostics.is_empty());
        assert_eq!(parsed[0].items[0].phrase, "see http://x.y");
        assert_eq!(parsed[0].items[0].translations, ["a // b"]);
    }

    #[test]
    fn model_bodies_skip_comment_lines_too() {
        let raw = sections(&[(2, "// note"), (3, "a = b")]);
        let (parsed, diagnostics) = parse_model(Path::new("m.ff"), &raw);
        assert!(diagnostics.is_empty());
        assert_eq!(parsed[0].items.len(), 1);
        assert_eq!(parsed[0].items[0].line, Some(3));
    }

    #[test]
    fn line_with_only_notes_has_a_separator_and_no_warning() {
        let raw = sections(&[(3, "的 [de] = (used after an attribute)")]);
        let (parsed, diagnostics) = parse_vocabulary(Path::new("v.ff"), &raw);
        assert!(diagnostics.is_empty());
        assert!(parsed[0].items[0].translations.is_empty());
        assert_eq!(parsed[0].items[0].notes, ["used after an attribute"]);
    }

    #[test]
    fn vocabulary_line_without_separator_warns_with_the_whole_line() {
        let raw = sections(&[(7, "们 [-men]")]);
        let (parsed, diagnostics) = parse_vocabulary(Path::new("v.ff"), &raw);
        assert_eq!(parsed[0].items.len(), 1);
        assert_eq!(
            rendered(&diagnostics),
            ["v.ff:7: warning[vocab-no-translation]: \"们 [-men]\" has no \" = translation\""]
        );
    }

    #[test]
    fn unbalanced_brackets_are_errors_naming_the_pair() {
        let raw = sections(&[(4, "a {n [x = b")]);
        let (parsed, diagnostics) = parse_vocabulary(Path::new("v.ff"), &raw);
        assert_eq!(parsed[0].items.len(), 1);
        assert_eq!(
            rendered(&diagnostics),
            [
                "v.ff:4: error[unbalanced-bracket]: unbalanced {} in \"a {n [x = b\"",
                "v.ff:4: error[unbalanced-bracket]: unbalanced [] in \"a {n [x = b\"",
                "v.ff:4: warning[vocab-no-translation]: \"a {n [x = b\" has no \" = translation\"",
            ]
        );
    }

    #[test]
    fn model_line_without_grammar_is_clean() {
        let raw = sections(&[(2, "שלום [shalom] = peace; hello (greeting)")]);
        let (parsed, diagnostics) = parse_model(Path::new("m.ff"), &raw);
        assert!(diagnostics.is_empty());
        assert_eq!(
            parsed[0].items,
            [ModelEntry {
                phrase: "שלום".into(),
                transcription: Some("shalom".into()),
                translations: vec!["peace".into(), "hello".into()],
                notes: vec!["greeting".into()],
                line: Some(2),
            }]
        );
    }

    #[test]
    fn model_grammar_tag_warns_and_is_left_out_of_the_entry() {
        let raw = sections(&[(2, "dog {n} = pies")]);
        let (parsed, diagnostics) = parse_model(Path::new("m.ff"), &raw);
        assert_eq!(parsed[0].items[0].phrase, "dog");
        assert_eq!(
            rendered(&diagnostics),
            [
                "m.ff:2: warning[model-grammar-tag]: model line \"dog {n} = pies\" has a {grammar} tag, which models do not take"
            ]
        );
    }

    #[test]
    fn model_line_without_translation_warns_per_type() {
        let raw = sections(&[(2, "dog")]);
        let (parsed, diagnostics) = parse_model(Path::new("m.ff"), &raw);
        assert_eq!(parsed[0].items.len(), 1);
        assert_eq!(
            rendered(&diagnostics),
            ["m.ff:2: warning[vocab-no-translation]: model line \"dog\" has no \" = translation\""]
        );
    }

    #[test]
    fn model_line_with_unbalanced_bracket_is_an_error() {
        let raw = sections(&[(2, "dog [x = pies")]);
        let (_, diagnostics) = parse_model(Path::new("m.ff"), &raw);
        let codes: Vec<_> = diagnostics.iter().map(|d| d.code).collect();
        assert_eq!(codes, ["unbalanced-bracket", "vocab-no-translation"]);
    }

    #[test]
    fn crlf_file_gives_the_same_entries_and_real_line_numbers() {
        let text = "document: d\ntype: vocabulary\ndata:\n  language: a\n  script: b\n\
                    === s ===\na [x] = b\nc = d\n"
            .replace('\n', "\r\n");
        let (parsed, diagnostics) = parse_document(Path::new("v.ff"), &text);
        assert!(diagnostics.is_empty());
        let Body::Vocabulary(sections) = parsed.unwrap().body else {
            panic!("expected a vocabulary body");
        };
        assert_eq!(sections[0].items[0].translations, ["b"]);
        assert_eq!(sections[0].items[1].translations, ["d"]);
        assert_eq!(sections[0].items[1].line, Some(8));
    }
}
