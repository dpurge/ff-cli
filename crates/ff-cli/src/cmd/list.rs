use std::io::Write;

use crate::RunError;
use crate::catalog::{Catalog, Document};
use crate::diag::{Diagnostic, Severity, count_of, counted};
use crate::model::{Body, Definition, DefinitionKind, VocabularyEntry};
use crate::select::{SectionArgs, Selection, section_ids};

const DEFINITION_COLUMNS: [&str; 4] = ["CODE", "NAME", "DOCUMENTS", "ENTRIES"];
const INFLECTION_COLUMNS: [&str; 6] = ["DOCUMENT", "ID", "LEMMA", "TAG", "FORMS", "PATH"];
const DOCUMENT_COLUMNS: [&str; 7] = [
    "DOCUMENT",
    "TYPE",
    "DATA",
    "TRANSLATION",
    "SECTIONS",
    "ITEMS",
    "PATH",
];
/// Shown where a document has no translation.
const ABSENT: &str = "-";
const TRANSLATION_JOINER: &str = "; ";

/// Prints the matching documents as a table; nothing at all (not even the header) when none match.
pub fn list_documents(
    catalog: &Catalog,
    selection: &Selection,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), RunError> {
    let mut rows: Vec<[String; 7]> = matching(catalog, selection).map(document_row).collect();
    if !rows.is_empty() {
        rows.insert(0, DOCUMENT_COLUMNS.map(String::from));
    }
    write_aligned(out, &rows)?;
    write_diagnostics_hint(err, &catalog.diagnostics)?;
    Ok(())
}

/// Prints one line per entry of the matching vocabulary documents, in file order.
pub fn list_vocabulary(
    catalog: &Catalog,
    selection: &Selection,
    sections: &SectionArgs,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), RunError> {
    let documents: Vec<&Document> = matching(catalog, selection)
        .filter(|document| matches!(document.body, Body::Vocabulary(_)))
        .collect();
    check_sections_known(&documents, vocabulary_section_ids(&documents), sections)?;
    let rows: Vec<[String; 3]> = documents
        .into_iter()
        .flat_map(|document| vocabulary_rows(document, sections))
        .collect();
    write_aligned(out, &rows)?;
    write_diagnostics_hint(err, &catalog.diagnostics)?;
    Ok(())
}

/// The section ids of the vocabulary documents, distinct, in file order.
fn vocabulary_section_ids(documents: &[&Document]) -> Vec<String> {
    let mut available: Vec<String> = Vec::new();
    for document in documents {
        if let Body::Vocabulary(sections) = &document.body {
            push_new(&mut available, section_ids(sections));
        }
    }
    available
}

fn push_new(available: &mut Vec<String>, ids: Vec<String>) {
    for id in ids {
        if !available.contains(&id) {
            available.push(id);
        }
    }
}

/// An id must exist in at least one of the listed documents (the others just have no rows for it).
fn check_sections_known(
    documents: &[&Document],
    available: Vec<String>,
    wanted: &SectionArgs,
) -> Result<(), RunError> {
    match (wanted.first_unknown(&available), documents) {
        (None, _) | (Some(_), []) => Ok(()),
        (Some(id), documents) => Err(RunError::SectionNotFound {
            id: id.to_string(),
            scope: match documents {
                [only] => format!("{} ({})", only.header.document, only.path.display()),
                several => format!("the {} selected documents", several.len()),
            },
            available,
        }),
    }
}

/// Prints one line per entry of the matching inflection documents, in file order:
/// DOCUMENT ID LEMMA TAG FORMS PATH.
pub fn list_inflections(
    catalog: &Catalog,
    selection: &Selection,
    sections: &SectionArgs,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), RunError> {
    let documents: Vec<&Document> = matching(catalog, selection)
        .filter(|document| matches!(document.body, Body::Inflection(_)))
        .collect();
    let mut available = Vec::new();
    for document in &documents {
        if let Body::Inflection(entries) = &document.body {
            push_new(
                &mut available,
                entries.iter().map(|entry| entry.id.clone()).collect(),
            );
        }
    }
    check_sections_known(&documents, available, sections)?;
    let mut rows: Vec<[String; 6]> = documents
        .iter()
        .flat_map(|document| inflection_rows(document, sections))
        .collect();
    if !rows.is_empty() {
        rows.insert(0, INFLECTION_COLUMNS.map(String::from));
    }
    write_aligned(out, &rows)?;
    write_diagnostics_hint(err, &catalog.diagnostics)?;
    Ok(())
}

fn inflection_rows(document: &Document, wanted: &SectionArgs) -> Vec<[String; 6]> {
    let Body::Inflection(entries) = &document.body else {
        return Vec::new();
    };
    entries
        .iter()
        .filter(|entry| wanted.selects(&entry.id))
        .map(|entry| {
            let lemma = entry.lemma.as_ref();
            [
                document.header.document.clone(),
                entry.id.clone(),
                lemma.map(|lemma| lemma.phrase.clone()).unwrap_or_default(),
                lemma
                    .and_then(|lemma| lemma.tag.clone())
                    .unwrap_or_default(),
                entry.forms.len().to_string(),
                document.path.display().to_string(),
            ]
        })
        .collect()
}

/// Prints the declared languages or scripts sorted by code, with the number of documents that
/// use each as their data language or script and the number of entries in those documents;
/// nothing at all when none is declared.
pub fn list_definitions(
    catalog: &Catalog,
    kind: DefinitionKind,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), RunError> {
    let mut rows: Vec<[String; 4]> = declared_in_code_order(catalog, kind)
        .iter()
        .map(|definition| definition_row(catalog, kind, definition))
        .collect();
    if !rows.is_empty() {
        rows.insert(0, DEFINITION_COLUMNS.map(String::from));
    }
    write_aligned(out, &rows)?;
    write_diagnostics_hint(err, &catalog.diagnostics)?;
    Ok(())
}

/// One entry per code: a code declared twice keeps its first definition.
fn declared_in_code_order(catalog: &Catalog, kind: DefinitionKind) -> Vec<&Definition> {
    let mut definitions: Vec<&Definition> = catalog.definitions(kind).iter().collect();
    definitions.sort_by(|a, b| a.code.cmp(&b.code));
    definitions.dedup_by(|later, earlier| later.code == earlier.code);
    definitions
}

fn definition_row(catalog: &Catalog, kind: DefinitionKind, definition: &Definition) -> [String; 4] {
    let users: Vec<&Document> = catalog
        .documents
        .iter()
        .filter(|document| document.header.data.code(kind) == definition.code)
        .collect();
    let entries: usize = users
        .iter()
        .map(|document| document.body.entry_count())
        .sum();
    [
        definition.code.clone(),
        definition.name.clone(),
        users.len().to_string(),
        entries.to_string(),
    ]
}

fn matching<'a>(
    catalog: &'a Catalog,
    selection: &'a Selection,
) -> impl Iterator<Item = &'a Document> {
    catalog
        .documents
        .iter()
        .filter(|document| selection.matches(&document.header))
}

/// Details live in `ff check`; `list` only says that there is something to look at.
pub(crate) fn write_diagnostics_hint(
    err: &mut impl Write,
    diagnostics: &[Diagnostic],
) -> std::io::Result<()> {
    if diagnostics.is_empty() {
        return Ok(());
    }
    writeln!(
        err,
        "{}, {}; run ff check",
        counted(count_of(diagnostics, Severity::Error), "error"),
        counted(count_of(diagnostics, Severity::Warning), "warning"),
    )
}

fn document_row(document: &Document) -> [String; 7] {
    let header = &document.header;
    [
        header.document.clone(),
        header.doc_type.to_string(),
        header.data.to_string(),
        header
            .translation
            .as_ref()
            .map_or_else(|| ABSENT.to_string(), |t| t.to_string()),
        document.body.section_count().to_string(),
        document.body.item_count().to_string(),
        document.path.display().to_string(),
    ]
}

/// Rows of `document`, section id and entry text; empty for anything but a vocabulary body.
fn vocabulary_rows(document: &Document, wanted: &SectionArgs) -> Vec<[String; 3]> {
    let Body::Vocabulary(sections) = &document.body else {
        return Vec::new();
    };
    wanted
        .select_sections(sections)
        .into_iter()
        .flat_map(|section| {
            section.items.iter().map(|entry| {
                [
                    document.header.document.clone(),
                    section.id.clone(),
                    entry_text(entry),
                ]
            })
        })
        .collect()
}

/// `phrase {grammar} [transcription] = tr1; tr2 (note1; note2)`, leaving out the parts that are absent.
fn entry_text(entry: &VocabularyEntry) -> String {
    let mut text = entry.phrase.clone();
    if let Some(grammar) = &entry.grammar {
        text.push_str(&format!(" {{{grammar}}}"));
    }
    if let Some(transcription) = &entry.transcription {
        text.push_str(&format!(" [{transcription}]"));
    }
    let translations = entry.translations.join(TRANSLATION_JOINER);
    let notes = format!("({})", entry.notes.join(TRANSLATION_JOINER));
    match (entry.translations.is_empty(), entry.notes.is_empty()) {
        (true, true) => {}
        (false, true) => text.push_str(&format!(" = {translations}")),
        (true, false) => text.push_str(&format!(" = {notes}")),
        (false, false) => text.push_str(&format!(" = {translations} {notes}")),
    }
    text
}

/// Prints the rows with every column but the last padded to its widest cell.
pub(crate) fn write_aligned<const COLUMNS: usize>(
    out: &mut impl Write,
    rows: &[[String; COLUMNS]],
) -> std::io::Result<()> {
    let widths: [usize; COLUMNS] = std::array::from_fn(|column| {
        rows.iter()
            .map(|row| row[column].chars().count())
            .max()
            .unwrap_or(0)
    });
    for row in rows {
        writeln!(out, "{}", format_row(row, &widths))?;
    }
    Ok(())
}

fn format_row<const COLUMNS: usize>(row: &[String; COLUMNS], widths: &[usize; COLUMNS]) -> String {
    let last = COLUMNS - 1;
    let cells: Vec<String> = row
        .iter()
        .zip(widths)
        .enumerate()
        .map(|(index, (cell, width))| {
            if index == last {
                cell.clone()
            } else {
                format!("{cell:<width$}")
            }
        })
        .collect();
    cells.join("  ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn hint(diagnostics: &[Diagnostic]) -> String {
        let mut buffer = Vec::new();
        write_diagnostics_hint(&mut buffer, diagnostics).unwrap();
        String::from_utf8(buffer).unwrap()
    }

    fn error() -> Diagnostic {
        Diagnostic::error(Path::new("a.ff"), None, "some-code", "message")
    }

    fn entry(
        grammar: Option<&str>,
        transcription: Option<&str>,
        translations: &[&str],
        notes: &[&str],
    ) -> VocabularyEntry {
        VocabularyEntry {
            phrase: "们".into(),
            grammar: grammar.map(String::from),
            transcription: transcription.map(String::from),
            translations: translations.iter().map(ToString::to_string).collect(),
            notes: notes.iter().map(ToString::to_string).collect(),
            line: Some(1),
        }
    }

    #[test]
    fn entry_text_leaves_out_absent_parts() {
        let cases = [
            (entry(None, None, &[], &[]), "们"),
            (entry(None, None, &["a"], &[]), "们 = a"),
            (entry(Some("pl"), None, &["a"], &[]), "们 {pl} = a"),
            (entry(None, Some("-men"), &[], &[]), "们 [-men]"),
            (
                entry(Some("pl"), Some("-men"), &["a", "b"], &[]),
                "们 {pl} [-men] = a; b",
            ),
            (
                entry(None, Some("de"), &["of", "~'s"], &["possessive particle"]),
                "们 [de] = of; ~'s (possessive particle)",
            ),
            (entry(None, None, &["a"], &["x", "y"]), "们 = a (x; y)"),
            (entry(None, None, &[], &["x"]), "们 = (x)"),
        ];
        for (entry, expected) in cases {
            assert_eq!(entry_text(&entry), expected);
        }
    }

    #[test]
    fn aligned_rows_pad_all_but_the_last_column_by_characters() {
        let rows = [
            ["ab".to_string(), "x".to_string(), "end".to_string()],
            ["你".to_string(), "yyy".to_string(), "end".to_string()],
        ];
        let mut buffer = Vec::new();
        write_aligned(&mut buffer, &rows).unwrap();
        assert_eq!(
            String::from_utf8(buffer).unwrap(),
            "ab  x    end\n你   yyy  end\n"
        );
    }

    #[test]
    fn hint_is_silent_without_diagnostics() {
        assert_eq!(hint(&[]), "");
    }

    #[test]
    fn hint_uses_the_singular_for_one_error() {
        assert_eq!(hint(&[error()]), "1 error, 0 warnings; run ff check\n");
    }

    #[test]
    fn hint_counts_each_severity() {
        let warning = Diagnostic {
            severity: Severity::Warning,
            ..error()
        };
        assert_eq!(
            hint(&[error(), error(), warning]),
            "2 errors, 1 warning; run ff check\n"
        );
    }
}
