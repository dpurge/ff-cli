use std::path::PathBuf;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};

use crate::model::DocType;
use crate::select::{SectionArgs, Selection};

#[derive(Debug, Parser)]
#[command(
    name = "ff",
    version,
    about = "List, check, export to CSV and edit PhraseForge data files"
)]
pub struct Cli {
    /// Directory searched recursively for .ff files (repeatable); overrides PHRASEFORGE_PATH and
    /// the `path` list in the config file
    #[arg(short = 'p', long = "path", value_name = "DIR", global = true)]
    pub paths: Vec<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// List data
    List {
        #[command(subcommand)]
        kind: ListKind,
    },
    /// Describe data in markdown
    Describe {
        #[command(subcommand)]
        kind: DescribeKind,
    },
    /// Report problems in the data files
    Check(SelectionOptions),
    /// Write vocabulary or model documents as tab-separated CSV, inflection documents as yaml or json
    #[command(mut_arg(
        "id",
        |argument| argument.help(
            "Document id (same as --document); leave it out to export ALL documents of the TYPE that match the filters, which needs -o DIR/"
        )
    ))]
    Export(ExportArgs),
    /// Open a document in your editor
    #[command(
        override_usage = "ff edit [OPTIONS] <vocabulary|text|dialog|model|inflection> <DOCUMENT>",
        mut_arg("id", |argument| argument.value_name("DOCUMENT").help(
            "Document id (required; same as --document)"
        ))
    )]
    Edit(EditArgs),
    /// Print a tab-completion script for a shell
    Completions {
        /// Shell to print the script for: bash or powershell
        #[arg(value_enum)]
        shell: Shell,
    },
    /// Print the completion candidates for the words typed so far (used by the completion scripts)
    #[command(name = "__complete", hide = true)]
    Complete(CompleteArgs),
}

/// The document types, as the command line names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocTypeArg {
    Vocabulary,
    Text,
    Dialog,
    Model,
    Inflection,
}

impl From<DocTypeArg> for DocType {
    fn from(arg: DocTypeArg) -> Self {
        match arg {
            DocTypeArg::Vocabulary => DocType::Vocabulary,
            DocTypeArg::Text => DocType::Text,
            DocTypeArg::Dialog => DocType::Dialog,
            DocTypeArg::Model => DocType::Model,
            DocTypeArg::Inflection => DocType::Inflection,
        }
    }
}

/// The options that select documents by header fields; see `Selection`.
#[derive(Debug, Default, Clone, Args)]
pub struct SelectionOptions {
    /// Document id (same as --document)
    #[arg(value_name = "DOCUMENT", conflicts_with = "document")]
    pub id: Option<String>,
    /// Document id (same as the positional DOCUMENT)
    #[arg(short = 'd', long)]
    pub document: Option<String>,
    /// Language code of the data
    #[arg(short = 'l', long)]
    pub language: Option<String>,
    /// Language code of the translation (documents without a translation never match)
    #[arg(short = 't', long)]
    pub translation: Option<String>,
    /// Script code of the data
    #[arg(long)]
    pub script: Option<String>,
}

impl From<SelectionOptions> for Selection {
    fn from(options: SelectionOptions) -> Self {
        Selection {
            id: options.id,
            document: options.document,
            language: options.language,
            translation: options.translation,
            script: options.script,
        }
    }
}

/// The `-s/--section` option; see `SectionArgs`.
#[derive(Debug, Default, Clone, Args)]
pub struct SectionOptions {
    /// Section id (repeatable, or comma-separated); sections keep file order and an id matches
    /// every section that has it
    #[arg(
        short = 's',
        long = "section",
        value_name = "ID",
        value_delimiter = ','
    )]
    pub ids: Vec<String>,
}

impl From<SectionOptions> for SectionArgs {
    fn from(options: SectionOptions) -> Self {
        SectionArgs { ids: options.ids }
    }
}

/// Arguments of `ff export`.
#[derive(Debug, Args)]
pub struct ExportArgs {
    // The value name lists the types so that clap's "missing argument" error and usage line show them.
    /// Document type; comes first: ff export TYPE [DOCUMENT]
    #[arg(value_name = "vocabulary|text|dialog|model|inflection", value_enum)]
    pub doc_type: DocTypeArg,

    #[command(flatten)]
    pub selection: SelectionOptions,

    #[command(flatten)]
    pub sections: SectionOptions,

    #[command(flatten)]
    pub output: OutputArgs,
}

/// The formats of `ff export inflection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ExportFormat {
    Yaml,
    Json,
}

impl ExportFormat {
    /// The file extension of a file written in this format.
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Yaml => "yaml",
            ExportFormat::Json => "json",
        }
    }
}

/// Arguments of `ff edit`.
#[derive(Debug, Args)]
pub struct EditArgs {
    // The value name lists the types so that clap's "missing argument" error and usage line show them.
    /// Document type; comes first: ff edit TYPE DOCUMENT
    #[arg(value_name = "vocabulary|text|dialog|model|inflection", value_enum)]
    pub doc_type: DocTypeArg,

    #[command(flatten)]
    pub selection: SelectionOptions,

    /// Editor command; overrides FF_EDITOR, the `editor` key of the config file, VISUAL and EDITOR.
    /// Split on whitespace without quote handling; the document path is appended as the last argument
    #[arg(long, value_name = "CMD")]
    pub editor: Option<String>,
}

/// Where `ff export` writes: stdout, one file, or a directory.
#[derive(Debug, Default, Args)]
pub struct OutputArgs {
    /// Write to FILE, or into DIR/ (a path ending in a separator, or an existing directory) as
    /// <document file name>.csv (.yaml or .json with --format); required with DIR/ when no DOCUMENT is given; default stdout
    #[arg(short = 'o', long = "output", value_name = "FILE|DIR/")]
    pub path: Option<PathBuf>,

    /// Overwrite files that already exist (only meaningful with -o)
    #[arg(long)]
    pub force: bool,

    /// Output format: required for inflection documents (yaml or json), not allowed for
    /// vocabulary and model documents (they are always CSV)
    #[arg(long, value_enum)]
    pub format: Option<ExportFormat>,
}

/// Arguments of `ff list vocabulary`.
#[derive(Debug, Args)]
pub struct ListVocabularyArgs {
    #[command(flatten)]
    pub selection: SelectionOptions,

    #[command(flatten)]
    pub sections: SectionOptions,
}

/// The shells `ff completions` has a script for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Shell {
    Bash,
    Powershell,
}

/// The words of the command line after `ff`, up to and including the word being completed.
#[derive(Debug, Args)]
pub struct CompleteArgs {
    #[arg(last = true, allow_hyphen_values = true)]
    pub words: Vec<String>,
}

/// The clap command tree of `ff`, with the global arguments copied into every subcommand.
pub fn command_tree() -> clap::Command {
    let mut tree = Cli::command();
    tree.build();
    tree
}

#[derive(Debug, Subcommand)]
pub enum ListKind {
    /// One row per document
    Documents(SelectionOptions),
    /// One line per vocabulary entry
    Vocabulary(ListVocabularyArgs),
    /// One line per inflection entry
    Inflections(ListVocabularyArgs),
    /// The declared languages, with how many documents and entries use each
    Languages,
    /// The declared scripts, with how many documents and entries use each
    Scripts,
    /// The word classes and categories of a language (tags and names only)
    Grammar(GrammarArgs),
}

#[derive(Debug, Subcommand)]
pub enum DescribeKind {
    /// Names, descriptions and tests of the classes, categories and values of a language
    Grammar(DescribeGrammarArgs),
}

/// Arguments of `ff list grammar`.
#[derive(Debug, Args)]
pub struct GrammarArgs {
    /// Language code of the grammar
    #[arg(short = 'l', long, required = true)]
    pub language: String,
}

/// Arguments of `ff describe grammar`.
#[derive(Debug, Args)]
pub struct DescribeGrammarArgs {
    #[command(flatten)]
    pub grammar: GrammarArgs,

    /// Class, category or value tags to describe; with none, everything is described
    #[arg(value_name = "TAG")]
    pub tags: Vec<String>,
}
