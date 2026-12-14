use std::io::Write;
use std::path::{Path, PathBuf};

use crate::RunError;
use crate::catalog::{Catalog, Document};
use crate::cli::{ExportFormat, OutputArgs};
use crate::cmd::list::write_diagnostics_hint;
use crate::csv::{write_model, write_vocabulary};
use crate::diag::Diagnostic;
use crate::inflection_check::inflection_diagnostics;
use crate::inflection_export::{self, ExportHeader};
use crate::model::{Body, DocType, InflectionEntry};
use crate::output::{self, OutputTarget};
use crate::select::{SectionArgs, Selection, entry_ids, resolve_all, resolve_first, section_ids};

/// Exports the documents of `doc_type` that the selection matches as CSV. With a DOCUMENT that is
/// the first match, written to stdout (`out`), a file or a directory; without one it is every
/// match, written into the `-o` directory. Before writing, one line on `err` names each document.
/// The diagnostics hint on `err` after the export counts only the problems of the exported
/// documents.
pub fn export(
    catalog: &Catalog,
    doc_type: DocType,
    selection: &Selection,
    sections: &SectionArgs,
    output: &OutputArgs,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), RunError> {
    let format = check_format(doc_type, output.format)?;
    if selection.document_id().is_none() {
        return export_all(catalog, doc_type, selection, sections, output, format, err);
    }
    let matches = resolve_first(catalog, doc_type, selection)?;
    let document = matches.first;
    // Rendered before anything is printed or created, so a failing export leaves no trace.
    let csv = render(catalog, document, sections, format)?;
    let target = output::target_for(output.path.as_deref(), &document.path, extension(format))?;
    let mut file = match &target {
        OutputTarget::Stdout => None,
        OutputTarget::File(path) => Some((path, output::open(path, output.force)?)),
    };
    writeln!(
        err,
        "{}",
        identification_line("exporting", document, matches.others)
    )?;
    match &mut file {
        None => {
            out.write_all(&csv)?;
            out.flush()?;
        }
        Some((path, file)) => write_file(path, file, &csv)?,
    }
    write_diagnostics_hint(err, &own_diagnostics(catalog, &[document], format))?;
    Ok(())
}

/// One CSV per matching document in the `-o` directory. Everything is rendered and every target is
/// checked before the first file is created.
fn export_all(
    catalog: &Catalog,
    doc_type: DocType,
    selection: &Selection,
    sections: &SectionArgs,
    output: &OutputArgs,
    format: Option<ExportFormat>,
    err: &mut impl Write,
) -> Result<(), RunError> {
    let documents = resolve_all(catalog, doc_type, selection)?;
    // The type check comes first, so `ff export text` says "no CSV format", not "needs -o DIR/".
    let available: Vec<Vec<String>> = documents
        .iter()
        .map(|document| exportable_section_ids(document, format))
        .collect::<Result<_, _>>()?;
    let Some(directory) = output.path.as_deref() else {
        return Err(RunError::ExportAllNeedsDirectory { doc_type });
    };
    output::require_directory_for_all(directory)?;
    check_known_in_any(&documents, &available, sections)?;

    let mut planned: Vec<(&Document, PathBuf, Vec<u8>)> = Vec::new();
    for (document, ids) in documents.iter().zip(&available) {
        if !has_selected_section(sections, ids) {
            writeln!(
                err,
                "skipping {} {} ({}): none of the selected sections exist in it",
                document.header.doc_type,
                document.header.document,
                document.path.display()
            )?;
            continue;
        }
        let target = output::path_in(directory, &document.path, extension(format));
        planned.push((
            document,
            target,
            render(catalog, document, sections, format)?,
        ));
    }
    let pairs: Vec<(&Path, PathBuf)> = planned
        .iter()
        .map(|(document, target, _)| (document.path.as_path(), target.clone()))
        .collect();
    output::check_targets(&pairs, output.force)?;

    for (document, target, csv) in &planned {
        let mut file = output::open(target, output.force)?;
        writeln!(err, "{}", identification_line("exporting", document, 0))?;
        write_file(target, &mut file, csv)?;
    }
    let exported: Vec<&Document> = planned.iter().map(|(document, _, _)| *document).collect();
    write_diagnostics_hint(err, &own_diagnostics(catalog, &exported, format))?;
    Ok(())
}

fn write_file(path: &Path, file: &mut std::fs::File, csv: &[u8]) -> Result<(), RunError> {
    file.write_all(csv)
        .and_then(|()| file.flush())
        .map_err(|error| RunError::OutputWrite {
            path: path.to_path_buf(),
            error,
        })
}

/// The problems of the exported documents. An inflection export also counts the tag problems of
/// its tables, because the table is written even when its tags are wrong and the hint says so.
fn own_diagnostics(
    catalog: &Catalog,
    documents: &[&Document],
    format: Option<ExportFormat>,
) -> Vec<Diagnostic> {
    let tag_problems = if format.is_some() {
        inflection_diagnostics(catalog)
    } else {
        Vec::new()
    };
    catalog
        .diagnostics
        .iter()
        .chain(&tag_problems)
        .filter(|diagnostic| {
            documents
                .iter()
                .any(|document| diagnostic.path == document.path)
        })
        .cloned()
        .collect()
}

/// The section ids of a document that has a CSV format (vocabulary and model).
fn csv_section_ids(document: &Document) -> Result<Vec<String>, RunError> {
    match &document.body {
        Body::Vocabulary(sections) => Ok(section_ids(sections)),
        Body::Model(sections) => Ok(section_ids(sections)),
        Body::Text(_) | Body::Dialog(_) | Body::Inflection(_) => Err(no_csv_format(document)),
    }
}

fn no_csv_format(document: &Document) -> RunError {
    RunError::NoCsvFormat {
        id: document.header.document.clone(),
        doc_type: document.header.doc_type,
    }
}

/// True when no section was asked for (everything is written) or the document has one of them.
fn has_selected_section(wanted: &SectionArgs, available: &[String]) -> bool {
    wanted.ids.is_empty() || wanted.ids.iter().any(|id| available.contains(id))
}

/// Same rule as `list vocabulary`: an id is an error only when none of the documents has it.
fn check_known_in_any(
    documents: &[&Document],
    available: &[Vec<String>],
    wanted: &SectionArgs,
) -> Result<(), RunError> {
    let mut union: Vec<String> = Vec::new();
    for id in available.iter().flatten() {
        if !union.contains(id) {
            union.push(id.clone());
        }
    }
    match wanted.first_unknown(&union) {
        None => Ok(()),
        Some(id) => Err(RunError::SectionNotFound {
            id: id.to_string(),
            scope: match documents {
                [only] => format!("{} ({})", only.header.document, only.path.display()),
                several => format!("the {} selected documents", several.len()),
            },
            available: union,
        }),
    }
}

/// The format is required for inflection documents and not allowed for vocabulary and model
/// documents; text and dialog documents keep their own error (they have no export at all).
fn check_format(
    doc_type: DocType,
    format: Option<ExportFormat>,
) -> Result<Option<ExportFormat>, RunError> {
    match (doc_type, format) {
        (DocType::Inflection, None) => Err(RunError::FormatRequired),
        (DocType::Vocabulary | DocType::Model, Some(_)) => {
            Err(RunError::FormatNotForType { doc_type })
        }
        _ => Ok(format),
    }
}

fn extension(format: Option<ExportFormat>) -> &'static str {
    format.map_or("csv", ExportFormat::extension)
}

/// The ids of the sections (or inflection entries) a `-s` can name in this export.
fn exportable_section_ids(
    document: &Document,
    format: Option<ExportFormat>,
) -> Result<Vec<String>, RunError> {
    match (&document.body, format) {
        (Body::Inflection(entries), Some(_)) => Ok(entry_ids(entries)),
        _ => csv_section_ids(document),
    }
}

fn render(
    catalog: &Catalog,
    document: &Document,
    wanted: &SectionArgs,
    format: Option<ExportFormat>,
) -> Result<Vec<u8>, RunError> {
    let available = exportable_section_ids(document, format)?;
    if let Some(id) = wanted.first_unknown(&available) {
        return Err(RunError::SectionNotFound {
            id: id.to_string(),
            scope: format!("{} ({})", document.header.document, document.path.display()),
            available,
        });
    }
    if let (Body::Inflection(entries), Some(format)) = (&document.body, format) {
        let selected: Vec<&InflectionEntry> = entries
            .iter()
            .filter(|entry| wanted.selects(&entry.id))
            .collect();
        let header = ExportHeader {
            document: &document.header.document,
            language: &document.header.data.language,
            script: &document.header.data.script,
        };
        let grammar = catalog.grammar(&document.header.data.language);
        return inflection_export::render(header, &selected, grammar, format);
    }
    let mut csv = Vec::new();
    match &document.body {
        Body::Vocabulary(sections) => {
            write_vocabulary(&mut csv, &wanted.select_sections(sections))?
        }
        Body::Model(sections) => write_model(&mut csv, &wanted.select_sections(sections))?,
        Body::Text(_) | Body::Dialog(_) | Body::Inflection(_) => {
            return Err(no_csv_format(document));
        }
    }
    Ok(csv)
}

/// `<verb> <type> <id> (<data> -> <translation or ->) <path>` (`exporting` or `editing`), plus the
/// number of other documents that matched, so a silent first-match choice is visible.
pub fn identification_line(verb: &str, document: &Document, others: usize) -> String {
    let header = &document.header;
    let translation = header
        .translation
        .as_ref()
        .map_or_else(|| "-".to_string(), |translation| translation.to_string());
    let mut line = format!(
        "{verb} {} {} ({} -> {translation}) {}",
        header.doc_type,
        header.document,
        header.data,
        document.path.display()
    );
    if others > 0 {
        let noun = if others == 1 { "match" } else { "matches" };
        line.push_str(&format!(
            "; {others} more {noun}, narrow with --language/--translation/--script"
        ));
    }
    line
}
