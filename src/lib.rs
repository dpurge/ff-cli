pub mod catalog;
pub mod cli;
pub mod cmd;
pub mod codes;
pub mod config;
pub mod csv;
pub mod diag;
pub mod discover;
pub mod editor;
pub mod model;
pub mod output;
pub mod parse;
pub mod select;

use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use catalog::Catalog;
use cli::{Cli, Command, ListKind};
use config::ConfigError;
use editor::EditorSource;
use model::{DefinitionKind, DocType};
use select::ResolveError;

const MAX_LISTED_IDS: usize = 20;

/// Failures that stop the whole run (exit code 2), as opposed to bad data files.
#[derive(Debug)]
pub enum RunError {
    NoDataPath,
    Resolve(ResolveError),
    /// `export` of a text or dialog document.
    NoCsvFormat {
        id: String,
        doc_type: DocType,
    },
    /// `export TYPE` without a DOCUMENT needs `-o DIR/`.
    ExportAllNeedsDirectory {
        doc_type: DocType,
    },
    /// Export-all with `-o` naming something that is not a directory.
    OutputNotDirectory {
        path: PathBuf,
    },
    /// `-o DIR/` names a directory that does not exist (no directory is created).
    OutputDirectoryMissing {
        path: PathBuf,
    },
    /// Target files that exist and would be overwritten without `--force`.
    OutputExists {
        paths: Vec<PathBuf>,
    },
    /// Several documents would be written to the same file: `(target, sources)`.
    OutputCollision {
        collisions: Vec<(PathBuf, Vec<PathBuf>)>,
    },
    /// A target file could not be created or written.
    OutputWrite {
        path: PathBuf,
        error: io::Error,
    },
    /// `-s/--section` named an id that none of the selected documents has.
    SectionNotFound {
        id: String,
        /// Where it was looked for, e.g. `demo-hsk (<path>)`.
        scope: String,
        available: Vec<String>,
    },
    /// `ff edit TYPE` without a DOCUMENT: opening every match makes no sense.
    EditNeedsDocument {
        doc_type: DocType,
    },
    /// No layer names an editor; `config_file` is where the `editor` key would be read.
    NoEditor {
        config_file: Option<PathBuf>,
    },
    /// The editor program could not be started.
    EditorStart {
        program: String,
        source: EditorSource,
        error: io::Error,
    },
    Config(ConfigError),
    Io(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::NoDataPath => write!(
                f,
                "no data path configured (use --path, PHRASEFORGE_PATH or the config file)"
            ),
            RunError::Resolve(error) => write!(f, "{error}"),
            RunError::NoCsvFormat { id, doc_type } => write!(
                f,
                "export supports vocabulary and model documents only ({id} is a {doc_type}); \
                 text and dialog have no CSV format"
            ),
            RunError::ExportAllNeedsDirectory { doc_type } => write!(
                f,
                "exporting all {doc_type} documents needs -o DIR/ (a directory); \
                 stdout is not supported"
            ),
            RunError::OutputNotDirectory { path } => write!(
                f,
                "{} is not a directory; exporting all documents needs -o DIR/",
                path.display()
            ),
            RunError::OutputDirectoryMissing { path } => {
                write!(f, "output directory {} does not exist", path.display())
            }
            RunError::OutputExists { paths } => match paths.as_slice() {
                [only] => write!(
                    f,
                    "{} already exists; use --force to overwrite",
                    only.display()
                ),
                several => write!(
                    f,
                    "{} output files already exist: {}; use --force to overwrite",
                    several.len(),
                    joined_paths(several.iter().map(PathBuf::as_path))
                ),
            },
            RunError::OutputCollision { collisions } => {
                let described: Vec<String> = collisions
                    .iter()
                    .map(|(target, sources)| {
                        format!(
                            "{} (from {})",
                            target.display(),
                            joined_paths(sources.iter().map(PathBuf::as_path))
                        )
                    })
                    .collect();
                write!(
                    f,
                    "documents with the same file name would overwrite each other: {}",
                    described.join("; ")
                )
            }
            RunError::OutputWrite { path, error } => {
                write!(f, "cannot write {}: {error}", path.display())
            }
            RunError::SectionNotFound {
                id,
                scope,
                available,
            } => write!(
                f,
                "section '{id}' not found in {scope}; section ids: {}",
                listed_ids(available)
            ),
            RunError::EditNeedsDocument { doc_type } => write!(
                f,
                "editing needs a DOCUMENT id (ff edit {doc_type} DOCUMENT); \
                 run `ff list documents` to see the ids"
            ),
            RunError::NoEditor { config_file } => {
                let config = match config_file {
                    Some(file) => format!("`editor` in {}", file.display()),
                    None => "`editor` in the config file (its location is unknown: \
                             set FF_CONFIG)"
                        .to_string(),
                };
                write!(
                    f,
                    "no editor configured (use --editor, FF_EDITOR, {config}, VISUAL or EDITOR)"
                )
            }
            RunError::EditorStart {
                program,
                source,
                error,
            } => {
                write!(
                    f,
                    "cannot start editor '{program}' (from {source}): {error}"
                )?;
                if cfg!(windows) {
                    write!(
                        f,
                        "; an editor that is a .cmd or .bat file must be named with its extension"
                    )?;
                }
                Ok(())
            }
            RunError::Config(error) => write!(f, "{error}"),
            RunError::Io(error) => write!(f, "{error}"),
        }
    }
}

fn joined_paths<'a>(paths: impl Iterator<Item = &'a Path>) -> String {
    paths
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The ids comma-separated; past `MAX_LISTED_IDS` only the first ones, then `... and N more (M total)`.
fn listed_ids(ids: &[String]) -> String {
    if ids.len() <= MAX_LISTED_IDS {
        return ids.join(", ");
    }
    format!(
        "{}, ... and {} more ({} total)",
        ids[..MAX_LISTED_IDS].join(", "),
        ids.len() - MAX_LISTED_IDS,
        ids.len()
    )
}

impl From<ResolveError> for RunError {
    fn from(error: ResolveError) -> Self {
        RunError::Resolve(error)
    }
}

impl From<io::Error> for RunError {
    fn from(error: io::Error) -> Self {
        RunError::Io(error)
    }
}

/// How a run that did not fail ended; `ErrorsFound` maps to exit code 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Clean,
    ErrorsFound,
    /// `ff edit` ran the editor; the value is the exit code of `ff` (see `editor::exit_code_of`).
    EditorExited(u8),
}

pub fn run(cli: &Cli, out: &mut impl Write, err: &mut impl Write) -> Result<Outcome, RunError> {
    match &cli.command {
        Command::List { kind } => {
            let paths = config::resolve_data_paths(&cli.paths)?;
            let catalog = Catalog::load(&paths)?;
            match kind {
                ListKind::Documents(selection) => {
                    cmd::list::list_documents(&catalog, selection, out, err)?;
                }
                ListKind::Vocabulary(args) => {
                    cmd::list::list_vocabulary(
                        &catalog,
                        &args.selection,
                        &args.sections,
                        out,
                        err,
                    )?;
                }
                ListKind::Languages => {
                    cmd::list::list_definitions(&catalog, DefinitionKind::Language, out, err)?;
                }
                ListKind::Scripts => {
                    cmd::list::list_definitions(&catalog, DefinitionKind::Script, out, err)?;
                }
            }
            Ok(Outcome::Clean)
        }
        Command::Check(selection) => {
            cmd::check::check(&config::resolve_data_paths(&cli.paths)?, selection, out)
        }
        Command::Export(args) => {
            let catalog = Catalog::load(&config::resolve_data_paths(&cli.paths)?)?;
            cmd::export::export(
                &catalog,
                args.doc_type,
                &args.selection,
                &args.sections,
                &args.output,
                out,
                err,
            )?;
            Ok(Outcome::Clean)
        }
        Command::Edit(args) => {
            if args.selection.document_id().is_none() {
                return Err(RunError::EditNeedsDocument {
                    doc_type: args.doc_type,
                });
            }
            let catalog = Catalog::load(&config::resolve_data_paths(&cli.paths)?)?;
            cmd::edit::edit(
                &catalog,
                args.doc_type,
                &args.selection,
                args.editor.as_deref(),
                err,
            )
        }
        Command::Completions { shell } => {
            cmd::completions::print_script(*shell, out)?;
            Ok(Outcome::Clean)
        }
        Command::Complete(args) => {
            cmd::complete::run(&cli.paths, &args.words, out)?;
            Ok(Outcome::Clean)
        }
    }
}
