//! Text bodies, and the line helpers shared with dialog bodies.
//!
//! A text section is an optional first non-blank line `# Title`, then plain lines. Nothing in it
//! is checked: whatever the lines contain is kept.

use super::header::{RawLine, RawSection};
use crate::model::{Located, Text, TextSection};

const TITLE_MARK: &str = "# ";

pub fn parse_text_sections(sections: &[RawSection]) -> Vec<TextSection> {
    sections
        .iter()
        .map(|section| TextSection {
            id: section.fence.id.clone(),
            line: Some(section.fence.line),
            text: parse_text(section),
        })
        .collect()
}

fn parse_text(section: &RawSection) -> Text {
    let lines = lines_without_trailing_whitespace(section);
    let (title, body) = split_title(&lines);
    Text {
        title,
        lines: body
            .iter()
            .filter(|raw| !raw.text.is_empty())
            .map(located_trimmed)
            .collect(),
    }
}

/// Every line of a section (blank ones too), with trailing whitespace removed and indentation kept.
pub(super) fn lines_without_trailing_whitespace<'a>(section: &RawSection<'a>) -> Vec<RawLine<'a>> {
    section
        .lines
        .iter()
        .map(|raw| RawLine {
            number: raw.number,
            text: raw.text.trim_end(),
        })
        .collect()
}

/// Takes the title off when the first non-blank line is `# Title`; later `# ` lines stay ordinary.
/// Returns the lines after the title, or all lines when there is none.
pub(super) fn split_title<'l, 'a>(
    lines: &'l [RawLine<'a>],
) -> (Option<Located<String>>, &'l [RawLine<'a>]) {
    let Some(first) = lines.iter().position(|raw| !raw.text.is_empty()) else {
        return (None, lines);
    };
    match lines[first].text.strip_prefix(TITLE_MARK) {
        Some(title) => {
            let located = Located {
                value: title.trim().to_string(),
                line: Some(lines[first].number),
            };
            (Some(located), &lines[first + 1..])
        }
        None => (None, lines),
    }
}

/// The line text without indentation, with its line number.
pub(super) fn located_trimmed(raw: &RawLine) -> Located<String> {
    Located {
        value: raw.text.trim().to_string(),
        line: Some(raw.number),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::model::Body;
    use crate::parse::header::parse_document;

    const HEADER: &str = "document: demo\ntype: text\ndata:\n  language: ind\n  script: latn\n\n";

    /// Parses `body` as one text section whose fence is on line 7 (line 8 is the first body line).
    fn parse_body(body: &str, line_ending: &str, bom: bool) -> (Vec<TextSection>, usize) {
        let file = format!("{HEADER}=== t1 ===\n{body}").replace('\n', line_ending);
        let file = if bom { format!("\u{feff}{file}") } else { file };
        let (parsed, diagnostics) = parse_document(Path::new("demo.ff"), &file);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let parsed = parsed.unwrap();
        let items = parsed.body.item_count();
        match parsed.body {
            Body::Text(sections) => (sections, items),
            other => panic!("expected a text body, got {other:?}"),
        }
    }

    fn located(value: &str, line: u32) -> Located<String> {
        Located {
            value: value.into(),
            line: Some(line),
        }
    }

    fn text_of(body: &str) -> Text {
        parse_body(body, "\n", false).0.remove(0).text
    }

    #[test]
    fn title_then_lines() {
        let text = text_of("# Di sekolah\n\nHari ini.\n  Kita belajar.  \n");
        assert_eq!(text.title, Some(located("Di sekolah", 8)));
        assert_eq!(
            text.lines,
            [located("Hari ini.", 10), located("Kita belajar.", 11)]
        );
    }

    #[test]
    fn table_of_shapes() {
        let cases = [
            ("no title", "a\nb\n", None, vec![("a", 8), ("b", 9)]),
            ("title only", "# T\n", Some(("T", 8)), vec![]),
            (
                "blank lines before the title",
                "\n\n# T\nx\n",
                Some(("T", 10)),
                vec![("x", 11)],
            ),
            (
                "a later # line is ordinary",
                "# T\nx\n# not a title\n",
                Some(("T", 8)),
                vec![("x", 9), ("# not a title", 10)],
            ),
            (
                "a # line after a plain line is ordinary",
                "x\n# T\n",
                None,
                vec![("x", 8), ("# T", 9)],
            ),
            (
                "a # without a space is ordinary",
                "#T\nx\n",
                None,
                vec![("#T", 8), ("x", 9)],
            ),
            ("empty section", "", None, vec![]),
            ("blank lines only", "\n  \n\n", None, vec![]),
        ];
        for (name, body, title, lines) in cases {
            let text = text_of(body);
            let expected_title = title.map(|(value, line)| located(value, line));
            let expected_lines: Vec<_> = lines
                .into_iter()
                .map(|(value, line)| located(value, line))
                .collect();
            assert_eq!(text.title, expected_title, "{name}: title");
            assert_eq!(text.lines, expected_lines, "{name}: lines");
        }
    }

    #[test]
    fn crlf_and_bom_keep_line_numbers_and_strip_carriage_returns() {
        for (line_ending, bom) in [("\r\n", false), ("\n", true), ("\r\n", true)] {
            let (sections, items) = parse_body("# T\n\nx\ny\n", line_ending, bom);
            let text = &sections[0].text;
            assert_eq!(sections[0].line, Some(7), "{line_ending:?} bom={bom}");
            assert_eq!(
                text.title,
                Some(located("T", 8)),
                "{line_ending:?} bom={bom}"
            );
            assert_eq!(
                text.lines,
                [located("x", 10), located("y", 11)],
                "{line_ending:?} bom={bom}"
            );
            assert_eq!(items, 2);
        }
    }

    #[test]
    fn each_section_gets_its_own_text() {
        let file = format!("{HEADER}=== a ===\n# A\nx\n=== b ===\ny\nz\n");
        let (parsed, _) = parse_document(Path::new("demo.ff"), &file);
        let Body::Text(sections) = parsed.unwrap().body else {
            panic!("expected a text body");
        };
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].text.lines.len(), 1);
        assert_eq!(sections[1].id, "b");
        assert_eq!(sections[1].text.title, None);
        assert_eq!(sections[1].text.lines.len(), 2);
    }
}
