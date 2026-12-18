use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        })
    }
}

/// A problem found in a data file. Printed as `path:line: severity[code]: message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub path: PathBuf,
    pub line: Option<u32>,
    pub code: &'static str,
    pub message: String,
}

impl Diagnostic {
    pub fn error(
        path: &std::path::Path,
        line: Option<u32>,
        code: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self::new(Severity::Error, path, line, code, message)
    }

    pub fn warning(
        path: &std::path::Path,
        line: Option<u32>,
        code: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self::new(Severity::Warning, path, line, code, message)
    }

    fn new(
        severity: Severity,
        path: &std::path::Path,
        line: Option<u32>,
        code: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Diagnostic {
            severity,
            path: path.to_path_buf(),
            line,
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}[{}]: {}", self.severity, self.code, self.message)
    }
}

pub fn count_of(diagnostics: &[Diagnostic], severity: Severity) -> usize {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == severity)
        .count()
}

/// `1 error`, `0 errors`: the noun gets an `s` unless the count is exactly 1.
pub fn counted(count: usize, noun: &str) -> String {
    let suffix = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn diagnostic(severity: Severity, line: Option<u32>) -> Diagnostic {
        Diagnostic {
            severity,
            path: Path::new("dat/a.ff").to_path_buf(),
            line,
            code: "some-code",
            message: "something is wrong".into(),
        }
    }

    #[test]
    fn displays_error_with_line() {
        assert_eq!(
            diagnostic(Severity::Error, Some(7)).to_string(),
            "dat/a.ff:7: error[some-code]: something is wrong"
        );
    }

    #[test]
    fn displays_warning_without_line() {
        assert_eq!(
            diagnostic(Severity::Warning, None).to_string(),
            "dat/a.ff: warning[some-code]: something is wrong"
        );
    }

    #[test]
    fn counted_uses_singular_only_for_one() {
        assert_eq!(counted(0, "error"), "0 errors");
        assert_eq!(counted(1, "error"), "1 error");
        assert_eq!(counted(2, "warning"), "2 warnings");
        assert_eq!(counted(157, "file"), "157 files");
    }

    #[test]
    fn counts_by_severity() {
        let all = [
            diagnostic(Severity::Error, None),
            diagnostic(Severity::Warning, None),
            diagnostic(Severity::Warning, Some(1)),
        ];
        assert_eq!(count_of(&all, Severity::Error), 1);
        assert_eq!(count_of(&all, Severity::Warning), 2);
    }
}
