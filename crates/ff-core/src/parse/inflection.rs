//! Parser of inflection bodies: per `=== id ===` entry a lemma line, `##` lines that start blocks
//! of value tags, and form lines. Whole-line `//` comments are skipped like in vocabulary bodies.
//! The tags are only read here; `ff check` validates them against the grammar of the language.

use std::path::Path;

use super::header::{RawLine, RawSection};
use super::vocabulary::{BodyLine, is_comment, parse_line, split_pieces, unbalanced_diagnostics};
use crate::diag::Diagnostic;
use crate::model::{Form, InflectionEntry, Lemma, TagBlock};

const BLOCK_MARK: &str = "##";
const NOTES_OPEN: char = '(';
const NOTES_CLOSE: char = ')';

pub fn parse_inflection(
    path: &Path,
    sections: &[RawSection],
) -> (Vec<InflectionEntry>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let entries = sections
        .iter()
        .map(|section| parse_entry(path, section, &mut diagnostics))
        .collect();
    (entries, diagnostics)
}

fn parse_entry(
    path: &Path,
    section: &RawSection,
    diagnostics: &mut Vec<Diagnostic>,
) -> InflectionEntry {
    let mut entry = InflectionEntry {
        id: section.fence.id.clone(),
        line: Some(section.fence.line),
        lemma: None,
        blocks: Vec::new(),
        forms: Vec::new(),
    };
    let mut block_tags = String::new();
    let content_lines = section
        .lines
        .iter()
        .filter(|raw| !raw.text.trim().is_empty() && !is_comment(raw.text));
    for raw in content_lines {
        let text = raw.text.trim();
        if let Some(tags) = text.strip_prefix(BLOCK_MARK) {
            block_tags = tags.split_whitespace().collect::<Vec<_>>().join(" ");
            entry.blocks.push(TagBlock {
                tags: block_tags.clone(),
                line: Some(raw.number),
            });
        } else if entry.lemma.is_none() {
            entry.lemma = Some(parse_lemma(path, raw, text, diagnostics));
        } else {
            entry.forms.push(parse_form(
                path,
                &entry.id,
                raw,
                text,
                &block_tags,
                diagnostics,
            ));
        }
    }
    if entry.lemma.is_none() {
        diagnostics.push(Diagnostic::error(
            path,
            entry.line,
            "inflection-no-lemma",
            format!(
                "entry \"{}\" has no lemma line; the first line of an entry is the word or phrase with its {{class}} tag",
                entry.id
            ),
        ));
    }
    entry
}

fn parse_lemma(path: &Path, raw: &RawLine, text: &str, diagnostics: &mut Vec<Diagnostic>) -> Lemma {
    let line = parse_line(text);
    // The lemma translation is optional, so only the bracket errors of a vocabulary line apply.
    diagnostics.extend(unbalanced_diagnostics(path, raw.number, text, &line));
    Lemma {
        phrase: line.phrase,
        tag: line.grammar,
        transcription: line.transcription,
        translations: line.translations,
        notes: line.notes,
        line: Some(raw.number),
    }
}

/// A form line has no translation: a ` = translation` part is an error and is not kept.
fn parse_form(
    path: &Path,
    entry_id: &str,
    raw: &RawLine,
    text: &str,
    block_tags: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Form {
    let line = parse_form_line(text);
    diagnostics.extend(unbalanced_diagnostics(path, raw.number, text, &line));
    if line.has_separator {
        diagnostics.push(Diagnostic::error(
            path,
            Some(raw.number),
            "inflection-form-translation",
            format!(
                "entry \"{entry_id}\", form \"{}\": a form line has no \" = translation\"; only the lemma line has one, so remove the part after \"=\"",
                line.phrase
            ),
        ));
    }
    Form {
        text: line.phrase,
        tag: line.grammar,
        block_tags: block_tags.to_string(),
        transcription: line.transcription,
        notes: line.notes,
        line: Some(raw.number),
    }
}

/// The line parser of vocabulary lines reads notes only after `=`; a form line has notes at its
/// end instead, so a trailing `(...)` is taken off first.
fn parse_form_line(text: &str) -> BodyLine {
    let (rest, notes) = split_trailing_notes(text);
    let mut line = parse_line(rest);
    if !line.has_separator {
        line.notes = notes;
    }
    line
}

fn split_trailing_notes(text: &str) -> (&str, Vec<String>) {
    let notes_start = text
        .strip_suffix(NOTES_CLOSE)
        .and_then(|without_close| without_close.rfind(NOTES_OPEN));
    match notes_start {
        Some(start) => {
            let inside = &text[start + NOTES_OPEN.len_utf8()..text.len() - NOTES_CLOSE.len_utf8()];
            (text[..start].trim_end(), split_pieces(inside))
        }
        None => (text, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::header::SectionFence;

    fn section<'a>(lines: &[(u32, &'a str)]) -> RawSection<'a> {
        RawSection {
            fence: SectionFence {
                id: "gehen".into(),
                line: 1,
            },
            lines: lines
                .iter()
                .map(|&(number, text)| RawLine { number, text })
                .collect(),
        }
    }

    fn parse(lines: &[(u32, &str)]) -> (InflectionEntry, Vec<String>) {
        let (mut entries, diagnostics) = parse_inflection(Path::new("i.ff"), &[section(lines)]);
        let shown = diagnostics.iter().map(ToString::to_string).collect();
        (entries.remove(0), shown)
    }

    #[test]
    fn lemma_blocks_and_forms_are_read_with_their_lines() {
        let (entry, diagnostics) = parse(&[
            (2, "// comment"),
            (3, "gehen {V} [ge:en] = iść (verb)"),
            (4, "## ind  pres"),
            (5, "ich gehe {1 sg} [ix] (colloquial; rare)"),
            (6, ""),
            (7, "du gehst"),
            (8, "##"),
            (9, "er geht {3 sg}"),
        ]);

        assert_eq!(diagnostics, Vec::<String>::new());
        let lemma = entry.lemma.unwrap();
        assert_eq!(
            (lemma.phrase.as_str(), lemma.tag.as_deref(), lemma.line),
            ("gehen", Some("V"), Some(3))
        );
        assert_eq!(lemma.translations, ["iść"]);
        let blocks: Vec<_> = entry
            .blocks
            .iter()
            .map(|b| (b.tags.as_str(), b.line))
            .collect();
        assert_eq!(blocks, [("ind pres", Some(4)), ("", Some(8))]);
        let forms: Vec<_> = entry
            .forms
            .iter()
            .map(|f| {
                (
                    f.text.as_str(),
                    f.tag.as_deref(),
                    f.block_tags.as_str(),
                    f.line,
                )
            })
            .collect();
        assert_eq!(
            forms,
            [
                ("ich gehe", Some("1 sg"), "ind pres", Some(5)),
                ("du gehst", None, "ind pres", Some(7)),
                ("er geht", Some("3 sg"), "", Some(9)),
            ]
        );
        assert_eq!(entry.forms[0].transcription.as_deref(), Some("ix"));
        assert_eq!(entry.forms[0].notes, ["colloquial", "rare"]);
    }

    #[test]
    fn a_form_line_gives_no_missing_translation_warning_but_a_translation_is_an_error() {
        let (entry, diagnostics) =
            parse(&[(2, "gehen {V} = iść"), (3, "ich {1}"), (4, "du {2} = you")]);

        assert_eq!(entry.forms.len(), 2);
        assert_eq!(diagnostics.len(), 1);
        assert!(
            diagnostics[0].starts_with("i.ff:4: error[inflection-form-translation]"),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn an_entry_without_content_has_no_lemma() {
        let (entry, diagnostics) = parse(&[(2, ""), (3, "// only a comment")]);

        assert!(entry.lemma.is_none());
        assert!(
            diagnostics[0].starts_with("i.ff:1: error[inflection-no-lemma]"),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn a_hash_line_before_the_lemma_is_a_block_and_the_next_content_line_is_the_lemma() {
        let (entry, diagnostics) = parse(&[(2, "## ind"), (3, "ich")]);

        assert_eq!(entry.blocks.len(), 1);
        assert_eq!(entry.lemma.unwrap().phrase, "ich");
        assert_eq!(diagnostics, Vec::<String>::new());
    }
}
