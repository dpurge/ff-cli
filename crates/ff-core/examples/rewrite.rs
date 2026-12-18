//! Writes a document back in the canonical layout, to see what a rewrite changes.
//!
//!   cargo run -p ff-core --example rewrite -- DATA_DIR TYPE DOCUMENT_ID OUT.ff
//!
//! Reads the TYPE (vocabulary, model, text, dialog or inflection) document DOCUMENT_ID from
//! DATA_DIR and writes it to OUT.ff: comments are dropped, the line ending of the original is
//! kept. Compare OUT.ff with the original. OUT.ff must not exist yet. The diagnostics are printed
//! in the format of `ff check`.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use ff_core::catalog::Catalog;
use ff_core::write::{LineEnding, WriteError, write_file};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [data_dir, doc_type, id, out] = args.as_slice() else {
        eprintln!("usage: rewrite DATA_DIR TYPE DOCUMENT_ID OUT.ff");
        return ExitCode::FAILURE;
    };
    match rewrite(Path::new(data_dir), doc_type, id, Path::new(out)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn rewrite(data_dir: &Path, doc_type: &str, id: &str, out: &Path) -> Result<(), String> {
    let catalog = Catalog::load(&[data_dir.to_path_buf()]).map_err(|error| error.to_string())?;
    let matches: Vec<_> = catalog
        .documents
        .iter()
        .filter(|document| document.header.document == id)
        .filter(|document| document.header.doc_type.to_string() == doc_type)
        .collect();
    let [document] = matches.as_slice() else {
        let paths: Vec<String> = matches
            .iter()
            .map(|document| document.path.display().to_string())
            .collect();
        return Err(format!(
            "expected one {doc_type} document with id {id}, found {}: {}",
            matches.len(),
            paths.join(", ")
        ));
    };
    let original = fs::read_to_string(&document.path).map_err(|error| error.to_string())?;
    let ending = LineEnding::detect(&original);
    match write_file(
        out,
        &document.header,
        &document.body,
        Some(&catalog),
        ending,
        false,
    ) {
        Ok(warnings) => {
            for warning in warnings {
                eprintln!("{warning}");
            }
            println!("wrote {}", out.display());
            Ok(())
        }
        Err(WriteError::Invalid { diagnostics }) => {
            let lines: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
            Err(format!(
                "not written, the document is not valid:\n{}",
                lines.join("\n")
            ))
        }
        Err(other) => Err(other.to_string()),
    }
}
