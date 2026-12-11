use std::env;
use std::io::Write;

use crate::catalog::Catalog;
use crate::cmd::export::identification_line;
use crate::config::read_config_editor;
use crate::editor::{choose_editor, launch};
use crate::model::DocType;
use crate::select::{Selection, resolve_first};
use crate::{Outcome, RunError};

/// Opens the first document of `doc_type` that the selection matches in the chosen editor and waits
/// for it. Before starting, one line on `err` names the document (the same line as `export`, with
/// `editing`). The editor is chosen after the document is found, so a missing editor and a missing
/// document each give their own error and no line is printed for either.
pub fn edit(
    catalog: &Catalog,
    doc_type: DocType,
    selection: &Selection,
    editor_flag: Option<&str>,
    err: &mut impl Write,
) -> Result<Outcome, RunError> {
    let matches = resolve_first(catalog, doc_type, selection)?;
    let document = matches.first;
    let choice = choose_editor(editor_flag, |name| env::var_os(name), read_config_editor)?;
    writeln!(
        err,
        "{}",
        identification_line("editing", document, matches.others)
    )?;
    err.flush()?;
    Ok(Outcome::EditorExited(launch(&choice, &document.path)?))
}
