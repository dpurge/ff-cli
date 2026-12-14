use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{self, Path, PathBuf};

use crate::RunError;

/// Where one exported document goes.
#[derive(Debug, PartialEq, Eq)]
pub enum OutputTarget {
    Stdout,
    File(PathBuf),
}

/// The target of an export of the document read from `source`: stdout without `-o`, the `-o` file,
/// or `<file stem of source>.<extension>` inside the `-o` directory.
pub fn target_for(
    output: Option<&Path>,
    source: &Path,
    extension: &str,
) -> Result<OutputTarget, RunError> {
    let Some(output) = output else {
        return Ok(OutputTarget::Stdout);
    };
    if is_directory_path(output) {
        require_directory(output)?;
        Ok(OutputTarget::File(path_in(output, source, extension)))
    } else {
        Ok(OutputTarget::File(output.to_path_buf()))
    }
}

/// Export-all writes one file per document, so `-o` must name an existing directory.
pub fn require_directory_for_all(output: &Path) -> Result<(), RunError> {
    if !is_directory_path(output) {
        return Err(RunError::OutputNotDirectory {
            path: output.to_path_buf(),
        });
    }
    require_directory(output)
}

/// `<directory>/<file stem of source>.<extension>`.
pub fn path_in(directory: &Path, source: &Path, extension: &str) -> PathBuf {
    let mut name = source.file_stem().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(extension);
    directory.join(name)
}

/// Refuses a set of `(source, target)` pairs before anything is written: two sources with the same
/// target, or (without `force`) a target that already exists. Collisions are reported first
/// because `--force` does not resolve them.
pub fn check_targets(pairs: &[(&Path, PathBuf)], force: bool) -> Result<(), RunError> {
    let mut by_target: BTreeMap<&Path, Vec<&Path>> = BTreeMap::new();
    for (source, target) in pairs {
        by_target.entry(target).or_default().push(source);
    }
    let collisions: Vec<(PathBuf, Vec<PathBuf>)> = by_target
        .iter()
        .filter(|(_, sources)| sources.len() > 1)
        .map(|(target, sources)| {
            (
                target.to_path_buf(),
                sources.iter().map(|source| source.to_path_buf()).collect(),
            )
        })
        .collect();
    if !collisions.is_empty() {
        return Err(RunError::OutputCollision { collisions });
    }
    if force {
        return Ok(());
    }
    let existing: Vec<PathBuf> = pairs
        .iter()
        .map(|(_, target)| target)
        .filter(|target| target.exists())
        .cloned()
        .collect();
    if existing.is_empty() {
        Ok(())
    } else {
        Err(RunError::OutputExists { paths: existing })
    }
}

/// Creates `path` for writing. Without `force` an existing file is refused atomically
/// (`create_new`); with it the file is truncated.
pub fn open(path: &Path, force: bool) -> Result<File, RunError> {
    let mut options = OpenOptions::new();
    options.write(true);
    if force {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    options.open(path).map_err(|error| open_error(path, error))
}

fn open_error(path: &Path, error: io::Error) -> RunError {
    match error.kind() {
        ErrorKind::AlreadyExists => RunError::OutputExists {
            paths: vec![path.to_path_buf()],
        },
        _ => RunError::OutputWrite {
            path: path.to_path_buf(),
            error,
        },
    }
}

/// A path ending in a separator names a directory even before it exists.
fn is_directory_path(path: &Path) -> bool {
    path.is_dir() || path.to_string_lossy().ends_with(path::is_separator)
}

fn require_directory(path: &Path) -> Result<(), RunError> {
    if path.is_dir() {
        Ok(())
    } else {
        Err(RunError::OutputDirectoryMissing {
            path: path.to_path_buf(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_csv_name_replaces_the_extension_of_the_source() {
        assert_eq!(
            path_in(
                Path::new("out"),
                Path::new("data/x/demo-vocabulary-eng-latn.ff"),
                "csv"
            ),
            Path::new("out").join("demo-vocabulary-eng-latn.csv")
        );
        assert_eq!(
            path_in(Path::new("out"), Path::new("noext"), "csv"),
            Path::new("out").join("noext.csv")
        );
        assert_eq!(
            path_in(Path::new("out"), Path::new("verbs.ff"), "json"),
            Path::new("out").join("verbs.json")
        );
    }

    #[test]
    fn without_output_the_target_is_stdout() {
        assert_eq!(
            target_for(None, Path::new("a.ff"), "csv").unwrap(),
            OutputTarget::Stdout
        );
    }

    #[test]
    fn a_plain_path_is_the_file_itself() {
        assert_eq!(
            target_for(
                Some(Path::new("no-such-dir-xyz/out.csv")),
                Path::new("a.ff"),
                "csv"
            )
            .unwrap(),
            OutputTarget::File(PathBuf::from("no-such-dir-xyz/out.csv"))
        );
    }

    #[test]
    fn a_trailing_separator_names_a_directory_that_must_exist() {
        let error = target_for(
            Some(Path::new("no-such-dir-xyz/")),
            Path::new("a.ff"),
            "csv",
        )
        .unwrap_err();
        assert!(matches!(error, RunError::OutputDirectoryMissing { .. }));
    }

    #[test]
    fn collisions_are_found_before_existing_files() {
        let pairs = [
            (Path::new("a/x.ff"), PathBuf::from("out/x.csv")),
            (Path::new("b/x.ff"), PathBuf::from("out/x.csv")),
        ];
        let error = check_targets(&pairs, true).unwrap_err();
        assert!(matches!(error, RunError::OutputCollision { .. }));
    }
}
