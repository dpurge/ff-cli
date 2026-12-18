//! Dialog bodies.
//!
//! A dialog section is an optional first non-blank line `# Title`, then items in document order:
//!
//! - an unindented `@Name:` line (the whole line) opens a named turn, and `--:` opens an
//!   anonymous one;
//! - lines indented with two spaces or a tab belong to the open turn; a blank line ends the
//!   current paragraph of the turn;
//! - any other non-blank line (so `@A: text` too, and an indented line when no turn is open) is
//!   narration and closes the open turn.
//!
//! Nothing in it is checked: unfinished dialogs are kept as they are.

use super::header::{RawLine, RawSection};
use super::text::{lines_without_trailing_whitespace, located_trimmed, split_title};
use crate::model::{Dialog, DialogItem, DialogSection, Located, Turn};

const SPEAKER_MARK: char = '@';
const SPEAKER_END: char = ':';
const ANONYMOUS_TURN: &str = "--:";
const INDENTS: [&str; 2] = ["  ", "\t"];

pub fn parse_dialog_sections(sections: &[RawSection]) -> Vec<DialogSection> {
    sections
        .iter()
        .map(|section| DialogSection {
            id: section.fence.id.clone(),
            line: Some(section.fence.line),
            dialog: parse_dialog(section),
        })
        .collect()
}

fn parse_dialog(section: &RawSection) -> Dialog {
    let lines = lines_without_trailing_whitespace(section);
    let (title, body) = split_title(&lines);
    let mut builder = DialogBuilder::default();
    for raw in body {
        builder.add(raw);
    }
    Dialog {
        title,
        items: builder.finish(),
    }
}

/// The turn being read, its unfinished paragraph, and the items completed so far.
#[derive(Default)]
struct DialogBuilder {
    items: Vec<DialogItem>,
    open_turn: Option<Turn>,
    paragraph: Vec<Located<String>>,
}

impl DialogBuilder {
    fn add(&mut self, raw: &RawLine) {
        if raw.text.is_empty() {
            self.end_paragraph();
        } else if let Some(speaker) = turn_header(raw.text) {
            self.end_turn();
            self.open_turn = Some(Turn {
                speaker,
                paragraphs: Vec::new(),
                line: Some(raw.number),
            });
        } else if is_indented(raw.text) && self.open_turn.is_some() {
            self.paragraph.push(located_trimmed(raw));
        } else {
            self.end_turn();
            self.items.push(DialogItem::Narration(located_trimmed(raw)));
        }
    }

    fn finish(mut self) -> Vec<DialogItem> {
        self.end_turn();
        self.items
    }

    fn end_paragraph(&mut self) {
        if self.paragraph.is_empty() {
            return;
        }
        let paragraph = std::mem::take(&mut self.paragraph);
        if let Some(turn) = self.open_turn.as_mut() {
            turn.paragraphs.push(paragraph);
        }
    }

    fn end_turn(&mut self) {
        self.end_paragraph();
        self.items
            .extend(self.open_turn.take().map(DialogItem::Turn));
    }
}

fn is_indented(text: &str) -> bool {
    INDENTS.iter().any(|indent| text.starts_with(indent))
}

/// For an unindented turn header, the speaker: `Some(Some(name))` for `@Name:`, `Some(None)` for
/// `--:`; `None` when the line is not a header. A name is everything between `@` and the final
/// colon (it may contain colons), so `@A: text` is not a header but `@A: x:` is.
fn turn_header(text: &str) -> Option<Option<String>> {
    if text == ANONYMOUS_TURN {
        return Some(None);
    }
    let name = text
        .strip_prefix(SPEAKER_MARK)?
        .strip_suffix(SPEAKER_END)?
        .trim();
    (!name.is_empty()).then(|| Some(name.to_string()))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::model::Body;
    use crate::parse::header::parse_document;

    const HEADER: &str = "document: demo\ntype: dialog\ndata:\n  language: ind\n  script: latn\n\n";

    /// Parses `body` as one dialog section whose fence is on line 7 (line 8 is the first body line).
    fn parse_body(body: &str, line_ending: &str, bom: bool) -> (Vec<DialogSection>, usize) {
        let file = format!("{HEADER}=== d1 ===\n{body}").replace('\n', line_ending);
        let file = if bom { format!("\u{feff}{file}") } else { file };
        let (parsed, diagnostics) = parse_document(Path::new("demo.ff"), &file);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let parsed = parsed.unwrap();
        let items = parsed.body.item_count();
        match parsed.body {
            Body::Dialog(sections) => (sections, items),
            other => panic!("expected a dialog body, got {other:?}"),
        }
    }

    fn dialog_of(body: &str) -> Dialog {
        parse_body(body, "\n", false).0.remove(0).dialog
    }

    fn located(value: &str, line: u32) -> Located<String> {
        Located {
            value: value.into(),
            line: Some(line),
        }
    }

    fn turn(speaker: Option<&str>, line: u32, paragraphs: &[&[(&str, u32)]]) -> DialogItem {
        DialogItem::Turn(Turn {
            speaker: speaker.map(String::from),
            paragraphs: paragraphs
                .iter()
                .map(|lines| {
                    lines
                        .iter()
                        .map(|(value, line)| located(value, *line))
                        .collect()
                })
                .collect(),
            line: Some(line),
        })
    }

    fn narration(value: &str, line: u32) -> DialogItem {
        DialogItem::Narration(located(value, line))
    }

    #[test]
    fn table_of_shapes() {
        let cases = [
            (
                "named turn with indented lines in one paragraph",
                "@A:\n  Selamat pagi.\n  Apa kabar?\n",
                None,
                vec![turn(
                    Some("A"),
                    8,
                    &[&[("Selamat pagi.", 9), ("Apa kabar?", 10)]],
                )],
            ),
            (
                "anonymous turn",
                "--:\n  Halo.\n",
                None,
                vec![turn(None, 8, &[&[("Halo.", 9)]])],
            ),
            (
                "two paragraphs in one turn",
                "@A:\n  x\n  y\n\n  z\n",
                None,
                vec![turn(Some("A"), 8, &[&[("x", 9), ("y", 10)], &[("z", 12)]])],
            ),
            (
                "two turns, blank lines between them",
                "@A:\n  x\n\n@B:\n  y\n",
                None,
                vec![
                    turn(Some("A"), 8, &[&[("x", 9)]]),
                    turn(Some("B"), 11, &[&[("y", 12)]]),
                ],
            ),
            (
                "turns follow each other without a blank line",
                "@A:\n  x\n--:\n  y\n",
                None,
                vec![
                    turn(Some("A"), 8, &[&[("x", 9)]]),
                    turn(None, 10, &[&[("y", 11)]]),
                ],
            ),
            (
                "a tab also indents",
                "@A:\n\tx\n",
                None,
                vec![turn(Some("A"), 8, &[&[("x", 9)]])],
            ),
            (
                "a header without lines is an empty turn",
                "@A:\n@B:\n  y\n",
                None,
                vec![turn(Some("A"), 8, &[]), turn(Some("B"), 9, &[&[("y", 10)]])],
            ),
            (
                "a name may contain spaces",
                "@Dr. Li Wei:\n  x\n",
                None,
                vec![turn(Some("Dr. Li Wei"), 8, &[&[("x", 9)]])],
            ),
            (
                "an indented line before any header is narration",
                "  x\n@A:\n  y\n",
                None,
                vec![narration("x", 8), turn(Some("A"), 9, &[&[("y", 10)]])],
            ),
            (
                "an unindented line ends the turn and is narration",
                "@A:\n  x\nThey leave.\n  y\n",
                None,
                vec![
                    turn(Some("A"), 8, &[&[("x", 9)]]),
                    narration("They leave.", 10),
                    narration("y", 11),
                ],
            ),
            (
                "@A: with text on the same line is narration",
                "@A: hello\n  x\n",
                None,
                vec![narration("@A: hello", 8), narration("x", 9)],
            ),
            (
                "a name may contain a colon",
                "@A: x:\n  y\n",
                None,
                vec![turn(Some("A: x"), 8, &[&[("y", 9)]])],
            ),
            (
                "a header needs a name",
                "@:\n",
                None,
                vec![narration("@:", 8)],
            ),
            (
                "title, then a turn",
                "# 交際\n\n@Carmen:\n  你好\n",
                Some(("交際", 8)),
                vec![turn(Some("Carmen"), 10, &[&[("你好", 11)]])],
            ),
            (
                "a later # line is narration",
                "# T\n@A:\n  x\n# not a title\n",
                Some(("T", 8)),
                vec![
                    turn(Some("A"), 9, &[&[("x", 10)]]),
                    narration("# not a title", 11),
                ],
            ),
            (
                "no headers at all is all narration",
                "a\nb\n\nc\n",
                None,
                vec![narration("a", 8), narration("b", 9), narration("c", 11)],
            ),
            ("empty section", "", None, vec![]),
            ("title only", "# T\n", Some(("T", 8)), vec![]),
        ];
        for (name, body, title, items) in cases {
            let dialog = dialog_of(body);
            let expected_title = title.map(|(value, line)| located(value, line));
            assert_eq!(dialog.title, expected_title, "{name}: title");
            assert_eq!(dialog.items, items, "{name}: items");
        }
    }

    #[test]
    fn crlf_and_bom_keep_line_numbers_and_strip_carriage_returns() {
        for (line_ending, bom) in [("\r\n", false), ("\n", true), ("\r\n", true)] {
            let (sections, items) =
                parse_body("# T\n\n@A:\n  x\n\n  y\n--:\n  z\nEnd.\n", line_ending, bom);
            let dialog = &sections[0].dialog;
            let context = format!("{line_ending:?} bom={bom}");
            assert_eq!(dialog.title, Some(located("T", 8)), "{context}");
            assert_eq!(
                dialog.items,
                [
                    turn(Some("A"), 10, &[&[("x", 11)], &[("y", 13)]]),
                    turn(None, 14, &[&[("z", 15)]]),
                    narration("End.", 16),
                ],
                "{context}"
            );
            assert_eq!(items, 3, "{context}");
        }
    }
}
