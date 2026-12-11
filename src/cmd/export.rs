use std::io::Write;
use std::path::{Path, PathBuf};

use crate::RunError;
use crate::catalog::{Catalog, Document};
use crate::cli::OutputArgs;
use crate::cmd::list::write_diagnostics_hint;
use crate::csv::{write_model, write_vocabulary};
use crate::diag::Diagnostic;
use crate::model::{Body, DocType};
use crate::output::{self, OutputTarget};
use crate::select::{SectionArgs, Selection, resolve_all, resolve_first, section_ids};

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
    if selection.document_id().is_none() {
        return export_all(catalog, doc_type, selection, sections, output, err);
    }
    let matches = resolve_first(catalog, doc_type, selection)?;
    let document = matches.first;
    // Rendered before anything is printed or created, so a failing export leaves no trace.
    let csv = render(document, sections)?;
    let target = output::target_for(output.path.as_deref(), &document.path)?;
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
    write_diagnostics_hint(err, &own_diagnostics(catalog, &[document]))?;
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
    err: &mut impl Write,
) -> Result<(), RunError> {
    let documents = resolve_all(catalog, doc_type, selection)?;
    // The type check comes first, so `ff export text` says "no CSV format", not "needs -o DIR/".
    let available: Vec<Vec<String>> = documents
        .iter()
        .map(|document| csv_section_ids(document))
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
        let target = output::csv_path_in(directory, &document.path);
        planned.push((document, target, render(document, sections)?));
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
    write_diagnostics_hint(err, &own_diagnostics(catalog, &exported))?;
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

fn own_diagnostics(catalog: &Catalog, documents: &[&Document]) -> Vec<Diagnostic> {
    catalog
        .diagnostics
        .iter()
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
        Body::Text(_) | Body::Dialog(_) => Err(no_csv_format(document)),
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

fn render(document: &Document, wanted: &SectionArgs) -> Result<Vec<u8>, RunError> {
    let available = csv_section_ids(document)?;
    if let Some(id) = wanted.first_unknown(&available) {
        return Err(RunError::SectionNotFound {
            id: id.to_string(),
            scope: format!("{} ({})", document.header.document, document.path.display()),
            available,
        });
    }
    let mut csv = Vec::new();
    match &document.body {
        Body::Vocabulary(sections) => {
            write_vocabulary(&mut csv, &wanted.select_sections(sections))?
        }
        Body::Model(sections) => write_model(&mut csv, &wanted.select_sections(sections))?,
        Body::Text(_) | Body::Dialog(_) => return Err(no_csv_format(document)),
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
