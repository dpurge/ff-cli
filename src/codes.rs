use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::catalog::{Catalog, Document};
use crate::diag::Diagnostic;
use crate::model::{Definition, DefinitionKind, Origin};

/// The code of the run-level warning that says the code checks did not run for a kind.
pub const NO_DEFINITION_FILES: &str = "no-definition-files";

/// The code checks of `ff check`, for languages and for scripts. A kind with no definitions is
/// not checked; one warning, attached to the first search directory, says so.
pub fn code_diagnostics(catalog: &Catalog, dirs: &[PathBuf]) -> Vec<Diagnostic> {
    let Some(root) = dirs.first() else {
        return Vec::new();
    };
    DefinitionKind::ALL
        .into_iter()
        .flat_map(|kind| kind_diagnostics(catalog, kind, root))
        .collect()
}

fn kind_diagnostics(catalog: &Catalog, kind: DefinitionKind, root: &Path) -> Vec<Diagnostic> {
    let definitions = catalog.definitions(kind);
    if definitions.is_empty() {
        let message = format!("no {kind} definition files found, so {kind} codes were not checked");
        return vec![Diagnostic::warning(
            root,
            None,
            NO_DEFINITION_FILES,
            message,
        )];
    }
    let mut diagnostics = duplicate_codes(kind, definitions);
    diagnostics.extend(undefined_codes(catalog, kind, definitions));
    diagnostics
}

/// A code defined again, in the same file or another one, is reported at the later definition.
fn duplicate_codes(kind: DefinitionKind, definitions: &[Definition]) -> Vec<Diagnostic> {
    let mut first_origins: HashMap<&str, &Origin> = HashMap::new();
    let mut diagnostics = Vec::new();
    for definition in definitions {
        match first_origins.entry(&definition.code) {
            Entry::Vacant(slot) => {
                slot.insert(&definition.origin);
            }
            Entry::Occupied(first) => diagnostics.push(Diagnostic::error(
                &definition.origin.path,
                Some(definition.origin.line),
                "duplicate-code",
                format!(
                    "{kind} code \"{}\" is already defined at {}",
                    definition.code,
                    first.get()
                ),
            )),
        }
    }
    diagnostics
}

fn undefined_codes(
    catalog: &Catalog,
    kind: DefinitionKind,
    definitions: &[Definition],
) -> Vec<Diagnostic> {
    let declared: HashSet<&str> = definitions
        .iter()
        .map(|definition| definition.code.as_str())
        .collect();
    let mut diagnostics = Vec::new();
    for document in &catalog.documents {
        for (code, line) in codes_used(document, kind) {
            if !declared.contains(code) {
                diagnostics.push(Diagnostic::error(
                    &document.path,
                    line,
                    undefined_code_name(kind),
                    format!("{kind} \"{code}\" is not defined in any {kind} file"),
                ));
            }
        }
    }
    diagnostics
}

/// The data code and the translation code (if any) of a document, with their header lines.
fn codes_used(document: &Document, kind: DefinitionKind) -> Vec<(&str, Option<u32>)> {
    let lines = &document.header_lines;
    let mut used = vec![(document.header.data.code(kind), lines.data.line(kind))];
    if let Some(translation) = &document.header.translation {
        used.push((translation.code(kind), lines.translation.line(kind)));
    }
    used
}

fn undefined_code_name(kind: DefinitionKind) -> &'static str {
    match kind {
        DefinitionKind::Language => "undefined-language",
        DefinitionKind::Script => "undefined-script",
    }
}
