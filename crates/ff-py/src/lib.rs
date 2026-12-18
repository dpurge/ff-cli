//! The native half of the `ff` Python package.
//!
//! This module only moves data across the language boundary: documents and diagnostics travel as
//! JSON text, and every rule about `.ff` files (parsing, selection, validation, writing) is
//! `ff-core`'s. The Python package (`python/ff`) wraps it in dataclasses.

use std::fs;
use std::path::{Path, PathBuf};

use ff_core::catalog::Catalog as CoreCatalog;
use ff_core::diag::Diagnostic;
use ff_core::model::{Body, DocType, Header};
use ff_core::select::Selection;
use ff_core::write::{self, LineEnding, WriteError};
use pyo3::exceptions::{PyIndexError, PyOSError, PyValueError};
use pyo3::prelude::*;
use serde::{Deserialize, Serialize};

/// A document as Python sends and receives it: the header and the sections as `Body` gives them.
#[derive(Serialize, Deserialize)]
struct DocumentJson {
    header: Header,
    sections: serde_json::Value,
}

#[derive(Serialize)]
struct DocumentInfo<'a> {
    index: usize,
    path: String,
    header: &'a Header,
}

/// A diagnostic as Python receives it; `text` is the line `ff check` prints for it.
#[derive(Serialize)]
struct DiagnosticJson {
    severity: String,
    path: String,
    line: Option<u32>,
    code: &'static str,
    message: String,
    text: String,
}

impl From<&Diagnostic> for DiagnosticJson {
    fn from(diagnostic: &Diagnostic) -> Self {
        DiagnosticJson {
            severity: diagnostic.severity.to_string(),
            path: diagnostic.path.display().to_string(),
            line: diagnostic.line,
            code: diagnostic.code,
            message: diagnostic.message.clone(),
            text: diagnostic.to_string(),
        }
    }
}

/// What a render or a write came to: `ok` with the diagnostics (warnings) and, for a render, the
/// text; or not `ok` with the `kind` of failure.
#[derive(Serialize)]
struct Outcome {
    ok: bool,
    kind: &'static str,
    message: String,
    text: Option<String>,
    diagnostics: Vec<DiagnosticJson>,
}

impl Outcome {
    fn success(text: Option<String>, warnings: &[Diagnostic]) -> Self {
        Outcome {
            ok: true,
            kind: "",
            message: String::new(),
            text,
            diagnostics: warnings.iter().map(DiagnosticJson::from).collect(),
        }
    }

    fn failure(error: &WriteError) -> Self {
        let (kind, diagnostics) = match error {
            WriteError::Invalid { diagnostics } => ("invalid", diagnostics.as_slice()),
            WriteError::Exists { .. } => ("exists", &[][..]),
            WriteError::Io { .. } => ("io", &[][..]),
        };
        Outcome {
            ok: false,
            kind,
            message: error.to_string(),
            text: None,
            diagnostics: diagnostics.iter().map(DiagnosticJson::from).collect(),
        }
    }
}

fn to_json(value: &impl Serialize) -> PyResult<String> {
    serde_json::to_string(value).map_err(|error| PyValueError::new_err(error.to_string()))
}

fn line_ending_from(name: &str) -> PyResult<LineEnding> {
    match name {
        "lf" => Ok(LineEnding::Lf),
        "crlf" => Ok(LineEnding::CrLf),
        other => Err(PyValueError::new_err(format!(
            "line ending must be \"lf\" or \"crlf\", not \"{other}\""
        ))),
    }
}

fn doc_type_from(name: &str) -> PyResult<DocType> {
    serde_json::from_value(name.into()).map_err(|_| {
        PyValueError::new_err(format!(
            "unknown document type \"{name}\"; the types are vocabulary, text, dialog, model, inflection"
        ))
    })
}

/// The header and the body of a document sent as JSON.
fn parse_document(json: &str) -> PyResult<(Header, Body)> {
    let invalid =
        |error: serde_json::Error| PyValueError::new_err(format!("invalid document: {error}"));
    let document: DocumentJson = serde_json::from_str(json).map_err(invalid)?;
    let body =
        Body::sections_from_json(document.header.doc_type, document.sections).map_err(invalid)?;
    Ok((document.header, body))
}

/// The data under some directories: the documents, definitions and grammars `ff` finds there.
#[pyclass(module = "ff._native")]
struct Catalog {
    inner: CoreCatalog,
}

#[pymethods]
impl Catalog {
    /// Loads every `.ff` file under the directories. A file that cannot be parsed is skipped, like
    /// in `ff list`; an unreadable directory is an `OSError`.
    #[new]
    fn new(paths: Vec<String>) -> PyResult<Self> {
        let dirs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let inner =
            CoreCatalog::load(&dirs).map_err(|error| PyOSError::new_err(error.to_string()))?;
        Ok(Catalog { inner })
    }

    /// JSON list of `{index, path, header}` for every document, in path order.
    fn documents(&self) -> PyResult<String> {
        let infos: Vec<DocumentInfo> = self
            .inner
            .documents
            .iter()
            .enumerate()
            .map(|(index, document)| DocumentInfo {
                index,
                path: document.path.display().to_string(),
                header: &document.header,
            })
            .collect();
        to_json(&infos)
    }

    /// The indexes of the documents that match every given field (`Selection` of `ff list`).
    #[pyo3(signature = (doc_type=None, document=None, language=None, translation=None, script=None))]
    fn find(
        &self,
        doc_type: Option<&str>,
        document: Option<String>,
        language: Option<String>,
        translation: Option<String>,
        script: Option<String>,
    ) -> PyResult<Vec<usize>> {
        let doc_type = doc_type.map(doc_type_from).transpose()?;
        let selection = Selection {
            document,
            language,
            translation,
            script,
            ..Selection::default()
        };
        Ok(self
            .inner
            .documents
            .iter()
            .enumerate()
            .filter(|(_, found)| doc_type.is_none_or(|wanted| found.header.doc_type == wanted))
            .filter(|(_, found)| selection.matches(&found.header))
            .map(|(index, _)| index)
            .collect())
    }

    /// JSON `{header, sections}` of the document at `index`.
    fn document(&self, index: usize) -> PyResult<String> {
        let document = self
            .inner
            .documents
            .get(index)
            .ok_or_else(|| PyIndexError::new_err(format!("no document at index {index}")))?;
        to_json(&DocumentJson {
            header: document.header.clone(),
            sections: document.body.sections_to_json(),
        })
    }

    /// Checks a document as `ff check` would check a file at `target` and renders it. Returns
    /// JSON `{ok, kind, message, text, diagnostics}`.
    fn render(&self, target: &str, document: &str, ending: &str) -> PyResult<String> {
        let (header, body) = parse_document(document)?;
        let ending = line_ending_from(ending)?;
        let outcome =
            match write::render(Path::new(target), &header, &body, Some(&self.inner), ending) {
                Ok(rendered) => Outcome::success(Some(rendered.text), &rendered.warnings),
                Err(error) => Outcome::failure(&error),
            };
        to_json(&outcome)
    }

    /// Writes a document to `target` (see `render`). Returns JSON
    /// `{ok, kind, message, text, diagnostics}`; nothing is written unless `ok`.
    fn write(
        &self,
        target: &str,
        document: &str,
        ending: &str,
        overwrite: bool,
    ) -> PyResult<String> {
        let (header, body) = parse_document(document)?;
        let ending = line_ending_from(ending)?;
        let outcome = match write::write_file(
            Path::new(target),
            &header,
            &body,
            Some(&self.inner),
            ending,
            overwrite,
        ) {
            Ok(warnings) => Outcome::success(None, &warnings),
            Err(error) => Outcome::failure(&error),
        };
        to_json(&outcome)
    }
}

/// `"crlf"` when the file has CRLF line endings, else `"lf"`.
#[pyfunction]
fn line_ending(path: &str) -> PyResult<&'static str> {
    let text = fs::read_to_string(path).map_err(|error| PyOSError::new_err(error.to_string()))?;
    Ok(match LineEnding::detect(&text) {
        LineEnding::Lf => "lf",
        LineEnding::CrLf => "crlf",
    })
}

#[pymodule]
mod _native {
    #[pymodule_export]
    use super::Catalog;
    #[pymodule_export]
    use super::line_ending;
}
