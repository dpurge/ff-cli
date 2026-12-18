use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::catalog::Catalog;
use crate::codes::{NO_DEFINITION_FILES, code_diagnostics};
use crate::diag::{Diagnostic, Severity, count_of, counted};
use crate::select::{ResolveError, Selection};
use crate::{Outcome, RunError};

/// Prints the diagnostics (to stdout, ordered by path then line) and a summary line. Every file
/// is loaded and checked; a selection only narrows what is printed and counted.
pub fn check(
    dirs: &[PathBuf],
    selection: &Selection,
    out: &mut impl Write,
) -> Result<Outcome, RunError> {
    let mut catalog = Catalog::load(dirs)?;
    let mut diagnostics = std::mem::take(&mut catalog.diagnostics);
    diagnostics.extend(code_diagnostics(&catalog, dirs));
    sort_by_path_then_line(&mut diagnostics);
    let files = if selection.is_empty() {
        counted(catalog.file_count, "file")
    } else {
        keep_selected(&catalog, selection, &mut diagnostics)?
    };
    for diagnostic in &diagnostics {
        writeln!(out, "{diagnostic}")?;
    }
    let errors = count_of(&diagnostics, Severity::Error);
    writeln!(
        out,
        "{files}, {}, {}",
        counted(errors, "error"),
        counted(count_of(&diagnostics, Severity::Warning), "warning"),
    )?;
    Ok(if errors > 0 {
        Outcome::ErrorsFound
    } else {
        Outcome::Clean
    })
}

/// Keeps the diagnostics of the selected documents and the run-level warnings that the code
/// checks did not run. Definition files and files with an unparsable header are not documents,
/// so their diagnostics are dropped. Returns the file count for the summary: `M of N files`.
fn keep_selected(
    catalog: &Catalog,
    selection: &Selection,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<String, RunError> {
    let selected: HashSet<&Path> = catalog
        .documents
        .iter()
        .filter(|document| selection.matches(&document.header))
        .map(|document| document.path.as_path())
        .collect();
    if selected.is_empty() {
        return Err(ResolveError::NoMatch {
            described: selection.describe(),
        }
        .into());
    }
    diagnostics.retain(|diagnostic| {
        diagnostic.code == NO_DEFINITION_FILES || selected.contains(diagnostic.path.as_path())
    });
    Ok(format!(
        "{} of {}",
        selected.len(),
        counted(catalog.file_count, "file")
    ))
}

/// A diagnostic with no line sorts before the ones with a line. The sort is stable, so
/// diagnostics on the same line keep their detection order.
fn sort_by_path_then_line(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by(|a, b| a.path.cmp(&b.path).then(a.line.cmp(&b.line)));
}
