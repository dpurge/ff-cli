pub mod definition;
pub mod dialog;
pub mod grammar;
pub mod header;
pub mod header_lines;
pub mod inflection;
pub mod text;
pub mod vocabulary;

use std::fs;
use std::path::Path;

use crate::diag::Diagnostic;
use header::{Parsed, parse_text};

/// Reads and parses one file. Bad data never aborts: it becomes diagnostics.
pub fn load_file(path: &Path) -> (Option<Parsed>, Vec<Diagnostic>) {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let diagnostic = Diagnostic::error(path, None, "unreadable-file", error.to_string());
            return (None, vec![diagnostic]);
        }
    };
    match String::from_utf8(bytes) {
        Ok(text) => parse_text(path, &text),
        Err(error) => (None, vec![invalid_utf8(path, &error)]),
    }
}

fn invalid_utf8(path: &Path, error: &std::string::FromUtf8Error) -> Diagnostic {
    let valid_prefix = &error.as_bytes()[..error.utf8_error().valid_up_to()];
    let newlines = valid_prefix.iter().filter(|&&byte| byte == b'\n').count();
    let line = u32::try_from(newlines + 1).ok();
    let message = format!("file is not valid UTF-8: {}", error.utf8_error());
    Diagnostic::error(path, line, "invalid-utf8", message)
}
