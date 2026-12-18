//! The tab-separated vocabulary and model format: UTF-8, LF line ends, no quoting.

use std::io::{self, Write};

use crate::model::{ModelEntry, Section, VocabularyEntry};

const COLUMNS: [&str; 5] = ["Phrase", "Grammar", "Transcription", "Translation", "Notes"];
const SEPARATOR: &str = "\t";
const LIST_JOINER: &str = "; ";

/// Writes the header row, then for each section a `# === id ===` row followed by one row per
/// entry. Empty cells keep their TAB, so every entry row has five cells.
pub fn write_vocabulary<W: Write>(
    out: &mut W,
    sections: &[&Section<VocabularyEntry>],
) -> io::Result<()> {
    write_sections(out, sections, vocabulary_cells)
}

/// Like `write_vocabulary`, with an empty Grammar cell: a model entry has no grammar part.
pub fn write_model<W: Write>(out: &mut W, sections: &[&Section<ModelEntry>]) -> io::Result<()> {
    write_sections(out, sections, model_cells)
}

fn write_sections<W: Write, T>(
    out: &mut W,
    sections: &[&Section<T>],
    cells: fn(&T) -> [String; 5],
) -> io::Result<()> {
    write_row(out, &COLUMNS.map(String::from))?;
    for section in sections {
        write_row(out, &[format!("# === {} ===", section.id)])?;
        for entry in &section.items {
            write_row(out, &cells(entry))?;
        }
    }
    Ok(())
}

fn vocabulary_cells(entry: &VocabularyEntry) -> [String; 5] {
    cells_of(
        &entry.phrase,
        entry.grammar.clone(),
        &entry.transcription,
        &entry.translations,
        &entry.notes,
    )
}

fn model_cells(entry: &ModelEntry) -> [String; 5] {
    cells_of(
        &entry.phrase,
        None,
        &entry.transcription,
        &entry.translations,
        &entry.notes,
    )
}

fn cells_of(
    phrase: &str,
    grammar: Option<String>,
    transcription: &Option<String>,
    translations: &[String],
    notes: &[String],
) -> [String; 5] {
    [
        phrase.to_string(),
        grammar.unwrap_or_default(),
        transcription.clone().unwrap_or_default(),
        translations.join(LIST_JOINER),
        notes.join(LIST_JOINER),
    ]
}

/// One line ending in `\n` (also on Windows); a TAB inside a cell would shift the columns, so it
/// becomes a space.
fn write_row<W: Write>(out: &mut W, cells: &[String]) -> io::Result<()> {
    let cells: Vec<String> = cells.iter().map(|cell| cell.replace('\t', " ")).collect();
    out.write_all(cells.join(SEPARATOR).as_bytes())?;
    out.write_all(b"\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER_ROW: &str = "Phrase\tGrammar\tTranscription\tTranslation\tNotes\n";

    fn entry(phrase: &str) -> VocabularyEntry {
        VocabularyEntry {
            phrase: phrase.into(),
            grammar: None,
            transcription: None,
            translations: Vec::new(),
            notes: Vec::new(),
            line: Some(1),
        }
    }

    fn section(id: &str, items: Vec<VocabularyEntry>) -> Section<VocabularyEntry> {
        Section {
            id: id.into(),
            line: Some(1),
            items,
        }
    }

    fn written(sections: &[Section<VocabularyEntry>]) -> Vec<u8> {
        let sections: Vec<&Section<VocabularyEntry>> = sections.iter().collect();
        let mut out = Vec::new();
        write_vocabulary(&mut out, &sections).unwrap();
        out
    }

    fn written_text(sections: &[Section<VocabularyEntry>]) -> String {
        String::from_utf8(written(sections)).unwrap()
    }

    #[test]
    fn no_sections_write_the_header_only() {
        assert_eq!(written_text(&[]), HEADER_ROW);
    }

    #[test]
    fn a_full_entry_fills_all_five_cells() {
        let full = VocabularyEntry {
            grammar: Some("interj".into()),
            transcription: Some("nǐ hǎo".into()),
            translations: vec!["hello".into()],
            notes: vec!["greeting".into()],
            ..entry("你好")
        };
        assert_eq!(
            written_text(&[section("v01", vec![full])]),
            format!("{HEADER_ROW}# === v01 ===\n你好\tinterj\tnǐ hǎo\thello\tgreeting\n")
        );
    }

    #[test]
    fn absent_parts_leave_empty_cells_with_their_tabs() {
        let transcription_only = VocabularyEntry {
            transcription: Some("-men".into()),
            ..entry("们")
        };
        assert_eq!(
            written_text(&[section("v01", vec![entry("a"), transcription_only])]),
            format!("{HEADER_ROW}# === v01 ===\na\t\t\t\t\n们\t\t-men\t\t\n")
        );
    }

    #[test]
    fn translations_and_notes_are_joined_with_semicolon_and_space() {
        let many = VocabularyEntry {
            translations: vec!["a".into(), "b".into()],
            notes: vec!["x".into(), "y".into()],
            ..entry("p")
        };
        assert_eq!(
            written_text(&[section("s", vec![many])]),
            format!("{HEADER_ROW}# === s ===\np\t\t\ta; b\tx; y\n")
        );
    }

    #[test]
    fn notes_without_translation_leave_the_translation_cell_empty() {
        let notes_only = VocabularyEntry {
            notes: vec!["marker".into()],
            ..entry("了")
        };
        assert_eq!(
            written_text(&[section("s", vec![notes_only])]),
            format!("{HEADER_ROW}# === s ===\n了\t\t\t\tmarker\n")
        );
    }

    #[test]
    fn a_tab_inside_a_field_becomes_one_space() {
        let tabbed = VocabularyEntry {
            grammar: Some("g\tg".into()),
            translations: vec!["a\t\tb".into()],
            ..entry("p\tq")
        };
        assert_eq!(
            written_text(&[section("s", vec![tabbed])]),
            format!("{HEADER_ROW}# === s ===\np q\tg g\t\ta  b\t\n")
        );
    }

    #[test]
    fn sections_follow_each_other_in_the_given_order() {
        let sections = [
            section("v02", vec![entry("b")]),
            section("v01", vec![entry("a")]),
            section("v03", Vec::new()),
        ];
        assert_eq!(
            written_text(&sections),
            format!(
                "{HEADER_ROW}# === v02 ===\nb\t\t\t\t\n# === v01 ===\na\t\t\t\t\n# === v03 ===\n"
            )
        );
    }

    #[test]
    fn a_model_entry_has_an_empty_grammar_cell() {
        let model = Section {
            id: "m01".into(),
            line: Some(1),
            items: vec![ModelEntry {
                phrase: "שלום".into(),
                transcription: Some("shalom".into()),
                translations: vec!["peace".into(), "hello".into()],
                notes: vec!["greeting".into()],
                line: Some(1),
            }],
        };
        let mut out = Vec::new();
        write_model(&mut out, &[&model]).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{HEADER_ROW}# === m01 ===\nשלום\t\tshalom\tpeace; hello\tgreeting\n")
        );
    }

    #[test]
    fn output_is_lf_only_without_byte_order_mark() {
        let bytes = written(&[section("s", vec![entry("a")])]);
        assert!(bytes.ends_with(b"\n"));
        assert!(!bytes.contains(&b'\r'));
        assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    }
}
