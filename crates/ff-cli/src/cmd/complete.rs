//! Tab completion: decides what can follow the words typed so far. The shell scripts only pass
//! the words and show the answer.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::PathBuf;

use clap::{Arg, Command, ValueEnum};

use crate::catalog::Catalog;
use crate::cli::{DocTypeArg, command_tree};
use crate::config::resolve_data_paths;
use crate::model::{Body, DefinitionKind, DocType};
use crate::select::{Selection, entry_ids, section_ids};

/// Ids of the positional arguments in `cli.rs` that need special values.
const DOC_TYPE_ARG: &str = "doc_type";
const DOCUMENT_ARG: &str = "id";
/// The `list` subcommand whose rows are inflection entries.
const INFLECTIONS_COMMAND: &str = "inflections";

/// What an option takes as its value; `None` from `value_kind_of` means nothing is offered (the
/// shell falls back to file completion).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueKind {
    Language,
    Script,
    Document,
    Section,
}

fn value_kind_of(option: &Arg) -> Option<ValueKind> {
    match option.get_long()? {
        "language" | "translation" => Some(ValueKind::Language),
        "script" => Some(ValueKind::Script),
        "document" => Some(ValueKind::Document),
        "section" => Some(ValueKind::Section),
        _ => None,
    }
}

/// Prints the candidates for `words`, one per line. Completion must never disturb the shell, so
/// a data directory that cannot be resolved or read gives no values; subcommands, flags and type
/// names need no data and do not touch the path, config or catalog code.
pub fn run(cli_paths: &[PathBuf], words: &[String], out: &mut impl Write) -> io::Result<()> {
    let load = || load_catalog(cli_paths, words);
    for candidate in complete(words, load, &command_tree()) {
        writeln!(out, "{candidate}")?;
    }
    Ok(())
}

/// `--path` options typed in `words` win over the ones given to `__complete` itself.
fn load_catalog(cli_paths: &[PathBuf], words: &[String]) -> Option<Catalog> {
    let typed = typed_paths(words);
    let paths = resolve_data_paths(if typed.is_empty() { cli_paths } else { &typed }).ok()?;
    Catalog::load(&paths).ok()
}

/// The values of the `-p/--path` options among the words that are already finished.
fn typed_paths(words: &[String]) -> Vec<PathBuf> {
    let finished = words.split_last().map_or(&[][..], |(_, before)| before);
    Position::reach(&command_tree(), finished)
        .option_values("path")
        .map(PathBuf::from)
        .collect()
}

/// The sorted, unique candidates for the last of `words`, which may be empty. `load_catalog` is
/// called only when the candidates are document ids, section ids or language and script codes;
/// `None` from it means no values.
pub fn complete(
    words: &[String],
    load_catalog: impl FnOnce() -> Option<Catalog>,
    root: &Command,
) -> Vec<String> {
    let Some((current, before)) = words.split_last() else {
        return Vec::new();
    };
    let position = Position::reach(root, before);
    let candidates = match position.awaiting_value_of {
        Some(option) => values_of_option(option, current, &position, load_catalog),
        None => match position.attached_value(current) {
            Some((option, prefix, value)) => {
                values_of_option(option, value, &position, load_catalog)
                    .into_iter()
                    .map(|candidate| format!("{prefix}{candidate}"))
                    .collect()
            }
            None if current.starts_with('-') => position.flags(),
            None => position.subcommands_or_positional_values(load_catalog),
        },
    };
    let mut matching: Vec<String> = candidates
        .into_iter()
        .filter(|candidate| candidate.starts_with(current.as_str()))
        .collect();
    matching.sort();
    matching.dedup();
    matching
}

/// The candidates for the value of `option`, of which `typed` is already written.
fn values_of_option(
    option: &Arg,
    typed: &str,
    position: &Position,
    load_catalog: impl FnOnce() -> Option<Catalog>,
) -> Vec<String> {
    // Options with a fixed set of values (`--format`) offer exactly what clap accepts.
    let fixed: Vec<String> = option
        .get_possible_values()
        .iter()
        .filter(|value| !value.is_hide_set())
        .map(|value| value.get_name().to_owned())
        .collect();
    if !fixed.is_empty() {
        return fixed;
    }
    let Some(kind) = value_kind_of(option) else {
        return Vec::new();
    };
    if kind == ValueKind::Section && position.section_target().is_none() {
        return Vec::new();
    }
    let Some(catalog) = load_catalog() else {
        return Vec::new();
    };
    match kind {
        ValueKind::Language => codes(&catalog, DefinitionKind::Language),
        ValueKind::Script => codes(&catalog, DefinitionKind::Script),
        ValueKind::Document => position.document_ids(&catalog),
        ValueKind::Section => position.section_candidates(&catalog, typed),
    }
}

/// Declared codes plus the codes used by documents, as data or as translation.
fn codes(catalog: &Catalog, kind: DefinitionKind) -> Vec<String> {
    let declared = catalog.definitions(kind).iter().map(|d| d.code.clone());
    let used = catalog.documents.iter().flat_map(|document| {
        let header = &document.header;
        let translation = header.translation.iter();
        std::iter::once(&header.data)
            .chain(translation)
            .map(move |lang_script| lang_script.code(kind).to_owned())
    });
    declared
        .chain(used)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Where the typed words have led in the command tree.
struct Position<'a> {
    command: &'a Command,
    /// Non-option words that are not subcommand names, typed since `command` was reached.
    positionals: Vec<String>,
    /// Every option with a value typed so far, also before a subcommand name, in typing order.
    options: Vec<(&'a Arg, String)>,
    /// The option whose value is the word being completed.
    awaiting_value_of: Option<&'a Arg>,
}

impl<'a> Position<'a> {
    /// Walks the finished words: a subcommand name descends, an option that takes a value consumes
    /// the next word (unless the value is attached), any other word is a positional argument.
    fn reach(root: &'a Command, finished: &[String]) -> Self {
        let mut position = Position {
            command: root,
            positionals: Vec::new(),
            options: Vec::new(),
            awaiting_value_of: None,
        };
        let mut words = finished.iter();
        while let Some(word) = words.next() {
            if word.starts_with('-') {
                let Some((option, attached)) = position.parse_option(word) else {
                    continue;
                };
                if !option.get_action().takes_values() {
                    continue;
                }
                match attached
                    .map(str::to_owned)
                    .or_else(|| words.next().cloned())
                {
                    Some(value) => position.options.push((option, value)),
                    None => position.awaiting_value_of = Some(option),
                }
            } else if let Some(subcommand) = position.command.find_subcommand(word) {
                position.command = subcommand;
                position.positionals.clear();
            } else {
                position.positionals.push(word.clone());
            }
        }
        position
    }

    /// The option a word names and the value attached to it: `--language=heb`, `-lheb`.
    fn parse_option<'w>(&self, word: &'w str) -> Option<(&'a Arg, Option<&'w str>)> {
        let command: &'a Command = self.command;
        if let Some(long) = word.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            let option = command
                .get_arguments()
                .find(|arg| arg.get_long() == Some(name))?;
            return Some((option, value));
        }
        let mut chars = word.strip_prefix('-')?.chars();
        let short = chars.next()?;
        let rest = chars.as_str();
        let option = command
            .get_arguments()
            .find(|arg| arg.get_short() == Some(short))?;
        Some((option, (!rest.is_empty()).then_some(rest)))
    }

    /// For a word being completed that already has a value attached (`--language=h`, `-lh`): the
    /// option, the text before the value, and the value.
    fn attached_value<'w>(&self, current: &'w str) -> Option<(&'a Arg, &'w str, &'w str)> {
        let (option, value) = self.parse_option(current)?;
        let value = value?;
        if !option.get_action().takes_values() {
            return None;
        }
        let prefix = &current[..current.len() - value.len()];
        Some((option, prefix, value))
    }

    /// The values typed for the option with this long name.
    fn option_values<'s>(&'s self, long: &str) -> impl Iterator<Item = &'s str> {
        self.options
            .iter()
            .filter(move |(option, _)| option.get_long() == Some(long))
            .map(|(_, value)| value.as_str())
    }

    fn last_option_value(&self, long: &str) -> Option<&str> {
        self.option_values(long).last()
    }

    /// Short and long forms of the visible options.
    fn flags(&self) -> Vec<String> {
        self.command
            .get_arguments()
            .filter(|arg| !arg.is_hide_set())
            .flat_map(|arg| {
                let short = arg.get_short().map(|short| format!("-{short}"));
                let long = arg.get_long().map(|long| format!("--{long}"));
                short.into_iter().chain(long)
            })
            .collect()
    }

    /// Subcommand names while the command has subcommands, otherwise the values of the
    /// positional argument that comes next: type names, document ids, or the shells of
    /// `completions`.
    fn subcommands_or_positional_values(
        &self,
        load_catalog: impl FnOnce() -> Option<Catalog>,
    ) -> Vec<String> {
        if self.command.has_subcommands() {
            return self
                .command
                .get_subcommands()
                .filter(|subcommand| !subcommand.is_hide_set())
                .map(|subcommand| subcommand.get_name().to_owned())
                .collect();
        }
        let Some(next) = self.command.get_positionals().nth(self.positionals.len()) else {
            return Vec::new();
        };
        if next.get_id() == DOCUMENT_ARG {
            return load_catalog()
                .map(|catalog| self.document_ids(&catalog))
                .unwrap_or_default();
        }
        next.get_possible_values()
            .iter()
            .filter(|value| !value.is_hide_set())
            .map(|value| value.get_name().to_owned())
            .collect()
    }

    /// The word typed for the positional argument with this id, if the command has it.
    fn typed_positional(&self, id: &str) -> Option<&str> {
        let index = self
            .command
            .get_positionals()
            .position(|arg| arg.get_id() == id)?;
        self.positionals.get(index).map(String::as_str)
    }

    /// The document type typed as the TYPE positional, if it is a valid one.
    fn doc_type(&self) -> Option<DocType> {
        match self.typed_positional(DOC_TYPE_ARG) {
            Some(typed) => DocTypeArg::from_str(typed, false).ok().map(DocType::from),
            None => self.type_of_list_command(),
        }
    }

    /// `ff list inflections` has no TYPE positional but lists inflection documents only.
    fn type_of_list_command(&self) -> Option<DocType> {
        (self.command.get_name() == INFLECTIONS_COMMAND).then_some(DocType::Inflection)
    }

    /// The typed `-l`, `-t` and `--script` as a selection; ids are left out on purpose, they are
    /// what is being completed.
    fn filters(&self) -> Selection {
        let typed = |long| self.last_option_value(long).map(str::to_owned);
        Selection {
            language: typed("language"),
            translation: typed("translation"),
            script: typed("script"),
            ..Selection::default()
        }
    }

    /// Distinct ids of the documents of the typed type (any type when none is typed) that match
    /// the typed filters.
    fn document_ids(&self, catalog: &Catalog) -> Vec<String> {
        let doc_type = self.doc_type();
        let filters = self.filters();
        catalog
            .documents
            .iter()
            .filter(|document| doc_type.is_none_or(|wanted| document.header.doc_type == wanted))
            .filter(|document| filters.matches(&document.header))
            .map(|document| document.header.document.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// The type and id of the document whose sections `-s` completes: the typed id (positional or
    /// `-d`) and, for commands with a TYPE positional, the typed type; `list vocabulary` has no
    /// TYPE and means vocabulary documents. `None` while either is missing.
    fn section_target(&self) -> Option<(DocType, &str)> {
        let id = self
            .typed_positional(DOCUMENT_ARG)
            .or_else(|| self.last_option_value("document"))?;
        let has_type_argument = self
            .command
            .get_positionals()
            .any(|arg| arg.get_id() == DOC_TYPE_ARG);
        let doc_type = if has_type_argument {
            self.doc_type()?
        } else {
            self.type_of_list_command().unwrap_or(DocType::Vocabulary)
        };
        Some((doc_type, id))
    }

    /// The section ids of the one document the typed words resolve to, for the `-s` value of which
    /// `typed` is written. Only the piece after the last comma is completed; the pieces before it
    /// stay in the candidates and their ids are not offered again.
    fn section_candidates(&self, catalog: &Catalog, typed: &str) -> Vec<String> {
        let Some((doc_type, id)) = self.section_target() else {
            return Vec::new();
        };
        let filters = self.filters();
        let mut matching = catalog.documents.iter().filter(|document| {
            document.header.doc_type == doc_type
                && document.header.document == id
                && filters.matches(&document.header)
        });
        let (Some(document), None) = (matching.next(), matching.next()) else {
            return Vec::new();
        };
        let ids = match &document.body {
            Body::Vocabulary(sections) => section_ids(sections),
            Body::Model(sections) => section_ids(sections),
            Body::Inflection(entries) => entry_ids(entries),
            Body::Text(_) | Body::Dialog(_) => Vec::new(),
        };
        let kept = typed.rfind(',').map_or("", |comma| &typed[..=comma]);
        ids.into_iter()
            .filter(|id| !kept.split(',').any(|typed_id| typed_id == id))
            .map(|id| format!("{kept}{id}"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_catalog() -> Catalog {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        Catalog::load(&[root.join("data"), root.join("defs")]).unwrap()
    }

    fn complete_words(words: &[&str]) -> Vec<String> {
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        complete(&words, || Some(fixture_catalog()), &command_tree())
    }

    /// Completes against the documents under `tests/fixtures/export/<dir>`.
    fn complete_in(dir: &str, words: &[&str]) -> Vec<String> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/export");
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        let load = || Some(Catalog::load(&[root.join(dir)]).unwrap());
        complete(&words, load, &command_tree())
    }

    /// How many times the catalog is loaded while completing `words`.
    fn loads_for(words: &[&str]) -> usize {
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        let loads = std::cell::Cell::new(0);
        let load = || {
            loads.set(loads.get() + 1);
            Some(fixture_catalog())
        };
        complete(&words, load, &command_tree());
        loads.get()
    }

    #[test]
    fn positions_without_catalog_values_never_load_the_catalog() {
        let cases: [&[&str]; 25] = [
            &[""],
            &["l"],
            &["list", ""],
            &["list", "vocabulary", "--"],
            &["list", "vocabulary", "-"],
            &["list", "vocabulary", "--path", ""],
            &["list", "vocabulary", "-p", ""],
            &["list", "vocabulary", "-pdir"],
            &["list", "vocabulary", "--path=x"],
            &["completions", ""],
            &["list", "--nonsense", ""],
            &["export", ""],
            &["export", "v"],
            &["export", "-"],
            &["export", "--"],
            &["export", "vocabulary", "-o", ""],
            &["export", "vocabulary", "--output", ""],
            &["export", "vocabulary", "-ofile"],
            &["export", "vocabulary", "--output=f"],
            &["export", "vocabulary", "doc", "--force", "-"],
            &["edit", ""],
            &["edit", "vocabulary", "--editor", ""],
            &["edit", "vocabulary", "--editor=e"],
            &["export", "-s", ""],
            &["list", "vocabulary", "-s", ""],
        ];
        for case in cases {
            assert_eq!(loads_for(case), 0, "{case:?}");
        }
    }

    #[test]
    fn catalog_values_load_the_catalog_exactly_once() {
        let cases: [&[&str]; 11] = [
            &["list", "vocabulary", "-l", ""],
            &["list", "vocabulary", "-lh"],
            &["list", "documents", "--translation", ""],
            &["list", "vocabulary", "--script=h"],
            &["list", "documents", "-d", ""],
            &["check", ""],
            &["list", "documents", ""],
            &["export", "vocabulary", ""],
            &["edit", "model", ""],
            &["export", "vocabulary", "demo-hsk", "-s", ""],
            &["export", "vocabulary", "-d", ""],
        ];
        for case in cases {
            assert_eq!(loads_for(case), 1, "{case:?}");
        }
    }

    #[test]
    fn a_failed_load_gives_no_values() {
        let words = ["list", "vocabulary", "--language", ""].map(String::from);
        assert!(complete(&words, || None, &command_tree()).is_empty());
    }

    #[test]
    fn top_level_offers_visible_subcommands_only() {
        assert_eq!(
            complete_words(&[""]),
            [
                "check",
                "completions",
                "describe",
                "edit",
                "export",
                "help",
                "list"
            ]
        );
    }

    #[test]
    fn hidden_complete_command_is_never_offered() {
        assert_eq!(complete_words(&["__"]), Vec::<String>::new());
        assert!(!complete_words(&[""]).contains(&"__complete".to_string()));
    }

    #[test]
    fn subcommands_are_filtered_by_prefix_case_sensitively() {
        assert_eq!(complete_words(&["c"]), ["check", "completions"]);
        assert_eq!(complete_words(&["ch"]), ["check"]);
        assert_eq!(complete_words(&["C"]), Vec::<String>::new());
    }

    #[test]
    fn under_list_offers_the_list_kinds() {
        assert_eq!(
            complete_words(&["list", ""]),
            [
                "documents",
                "grammar",
                "help",
                "inflections",
                "languages",
                "scripts",
                "vocabulary"
            ]
        );
    }

    #[test]
    fn flags_of_a_subcommand_include_the_global_path() {
        assert_eq!(
            complete_words(&["list", "vocabulary", "--"]),
            [
                "--document",
                "--help",
                "--language",
                "--path",
                "--script",
                "--section",
                "--translation"
            ]
        );
        assert_eq!(
            complete_words(&["list", "vocabulary", "-"]),
            [
                "--document",
                "--help",
                "--language",
                "--path",
                "--script",
                "--section",
                "--translation",
                "-d",
                "-h",
                "-l",
                "-p",
                "-s",
                "-t"
            ]
        );
        assert_eq!(
            complete_words(&["list", "vocabulary", "--l"]),
            ["--language"]
        );
    }

    #[test]
    fn flags_of_the_root_come_from_the_root_command() {
        assert_eq!(complete_words(&["--"]), ["--help", "--path", "--version"]);
    }

    #[test]
    fn language_and_translation_values_are_declared_and_used_codes() {
        let expected = ["cmn", "eng", "heb", "ind", "pol", "yue"];
        assert_eq!(
            complete_words(&["list", "vocabulary", "--language", ""]),
            expected
        );
        assert_eq!(
            complete_words(&["list", "documents", "--translation", ""]),
            expected
        );
    }

    #[test]
    fn script_values_are_declared_and_used_codes() {
        assert_eq!(
            complete_words(&["list", "vocabulary", "--script", ""]),
            ["hans", "hant", "hebr", "latn"]
        );
    }

    #[test]
    fn document_values_are_distinct_ids() {
        assert_eq!(
            complete_words(&["list", "documents", "--document", "demo-h"]),
            ["demo-heb", "demo-hsk"]
        );
    }

    #[test]
    fn value_prefix_filters_candidates() {
        assert_eq!(
            complete_words(&["list", "vocabulary", "--language", "h"]),
            ["heb"]
        );
        assert_eq!(
            complete_words(&["list", "vocabulary", "--language", "x"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn path_value_offers_nothing() {
        assert_eq!(
            complete_words(&["list", "vocabulary", "--path", ""]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn unknown_previous_flag_gives_the_normal_candidates() {
        assert_eq!(
            complete_words(&["list", "--nonsense", ""]),
            [
                "documents",
                "grammar",
                "help",
                "inflections",
                "languages",
                "scripts",
                "vocabulary"
            ]
        );
    }

    #[test]
    fn a_finished_flag_value_is_skipped_when_walking_the_tree() {
        assert_eq!(
            complete_words(&["--path", "somewhere", "list", ""]),
            [
                "documents",
                "grammar",
                "help",
                "inflections",
                "languages",
                "scripts",
                "vocabulary"
            ]
        );
        assert_eq!(
            complete_words(&["list", "vocabulary", "--language", "heb", "--s"]),
            ["--script", "--section"]
        );
    }

    #[test]
    fn equals_form_keeps_the_flag_in_the_candidates() {
        assert_eq!(
            complete_words(&["list", "vocabulary", "--language=h"]),
            ["--language=heb"]
        );
        assert_eq!(
            complete_words(&["list", "vocabulary", "--path=h"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn completions_offers_the_shells_once() {
        assert_eq!(complete_words(&["completions", ""]), ["bash", "powershell"]);
        assert_eq!(complete_words(&["completions", "p"]), ["powershell"]);
        assert_eq!(
            complete_words(&["completions", "bash", ""]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn no_words_gives_no_candidates() {
        assert_eq!(complete_words(&[]), Vec::<String>::new());
    }

    #[test]
    fn export_and_edit_flags_have_short_and_long_forms() {
        assert_eq!(
            complete_words(&["export", "vocabulary", "-"]),
            [
                "--document",
                "--force",
                "--format",
                "--help",
                "--language",
                "--output",
                "--path",
                "--script",
                "--section",
                "--translation",
                "-d",
                "-h",
                "-l",
                "-o",
                "-p",
                "-s",
                "-t"
            ]
        );
        assert_eq!(complete_words(&["edit", "vocabulary", "--e"]), ["--editor"]);
        assert_eq!(complete_words(&["export", "vocabulary", "-l"]), ["-l"]);
    }

    #[test]
    fn export_and_edit_are_offered_as_subcommands() {
        assert_eq!(complete_words(&["e"]), ["edit", "export"]);
    }

    #[test]
    fn the_first_positional_of_export_and_edit_completes_the_types() {
        let types = ["dialog", "inflection", "model", "text", "vocabulary"];
        assert_eq!(complete_words(&["export", ""]), types);
        assert_eq!(complete_words(&["edit", ""]), types);
        assert_eq!(complete_words(&["export", "m"]), ["model"]);
        // An option and its value in front of the positional do not count as positionals.
        assert_eq!(complete_words(&["export", "-l", "heb", ""]), types);
        assert_eq!(complete_words(&["export", "-lheb", ""]), types);
    }

    #[test]
    fn the_second_positional_completes_ids_of_that_type() {
        assert_eq!(
            complete_words(&["export", "vocabulary", ""]),
            ["demo-heb", "demo-hsk"]
        );
        assert_eq!(complete_words(&["export", "model", ""]), ["demo-model"]);
        assert_eq!(
            complete_words(&["edit", "text", ""]),
            ["demo-cmn", "demo-soravia"]
        );
        assert_eq!(
            complete_words(&["edit", "dialog", "demo-c"]),
            ["demo-colloquial"]
        );
        assert_eq!(
            complete_words(&["export", "vocabulary", "x"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_third_positional_gets_nothing() {
        assert_eq!(
            complete_words(&["export", "vocabulary", "demo-heb", ""]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn ids_are_narrowed_by_the_typed_filters_in_every_spelling() {
        let cases: [(&[&str], &str); 10] = [
            (&["-l", "cmn"], "demo-hsk"),
            (&["-lcmn"], "demo-hsk"),
            (&["--language", "cmn"], "demo-hsk"),
            (&["--language=cmn"], "demo-hsk"),
            (&["--script", "hans"], "demo-hsk"),
            (&["--script=hans"], "demo-hsk"),
            (&["-t", "pol"], "demo-hsk"),
            (&["--translation", "pol"], "demo-hsk"),
            (&["-l", "heb"], "demo-heb"),
            (&["--script=hebr"], "demo-heb"),
        ];
        for (filters, expected) in cases {
            let words = [&["export", "vocabulary"][..], filters, &[""]].concat();
            assert_eq!(complete_words(&words), [expected], "{words:?}");
        }
        assert_eq!(
            complete_words(&[
                "export",
                "vocabulary",
                "-l",
                "cmn",
                "-t",
                "eng",
                "--script",
                "hant",
                ""
            ]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn typed_option_order_does_not_matter() {
        assert_eq!(
            complete_words(&["export", "-t", "pol", "vocabulary", ""]),
            ["demo-hsk"]
        );
        assert_eq!(
            complete_words(&["export", "vocabulary", "-t", "pol", ""]),
            ["demo-hsk"]
        );
        assert_eq!(
            complete_words(&["export", "vocabulary", "-tpol", ""]),
            ["demo-hsk"]
        );
    }

    #[test]
    fn the_document_positional_of_check_and_list_completes_ids() {
        assert_eq!(
            complete_words(&["check", "demo-h"]),
            ["demo-heb", "demo-hsk"]
        );
        assert_eq!(
            complete_words(&["list", "documents", "demo-i"]),
            ["demo-ind", "demo-isaenko"]
        );
        assert_eq!(
            complete_words(&["list", "vocabulary", ""]),
            [
                "demo-cmn",
                "demo-colloquial",
                "demo-heb",
                "demo-hsk",
                "demo-ind",
                "demo-isaenko",
                "demo-model",
                "demo-soravia"
            ]
        );
        assert_eq!(
            complete_words(&["list", "vocabulary", "-teng", "demo-"]),
            ["demo-cmn", "demo-heb", "demo-hsk", "demo-model"]
        );
        assert_eq!(
            complete_words(&["check", "--script", "hebr", ""]),
            ["demo-heb", "demo-model"]
        );
    }

    #[test]
    fn the_document_option_completes_ids_in_both_forms() {
        assert_eq!(
            complete_words(&["list", "documents", "-d", "demo-h"]),
            ["demo-heb", "demo-hsk"]
        );
        assert_eq!(
            complete_words(&["export", "vocabulary", "-d", "demo-"]),
            ["demo-heb", "demo-hsk"]
        );
        assert_eq!(
            complete_words(&["list", "documents", "--document=demo-hs"]),
            ["--document=demo-hsk"]
        );
        assert_eq!(
            complete_words(&["list", "documents", "-ddemo-hs"]),
            ["-ddemo-hsk"]
        );
    }

    #[test]
    fn attached_short_values_keep_their_flag() {
        assert_eq!(complete_words(&["list", "vocabulary", "-lh"]), ["-lheb"]);
        assert_eq!(
            complete_words(&["list", "vocabulary", "-teng", "-lc"]),
            ["-lcmn"]
        );
        assert_eq!(complete_words(&["list", "vocabulary", "-p"]), ["-p"]);
        assert_eq!(
            complete_words(&["list", "vocabulary", "-pdir"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn section_values_complete_ids_of_the_one_resolved_document() {
        assert_eq!(
            complete_in(
                "sections",
                &["export", "vocabulary", "demo-sections", "-s", "s0"]
            ),
            [
                "s01", "s02", "s03", "s04", "s05", "s06", "s07", "s08", "s09"
            ]
        );
        assert_eq!(
            complete_in(
                "all",
                &["export", "vocabulary", "demo-one", "--section", ""]
            ),
            ["s1", "s2"]
        );
        assert_eq!(
            complete_in("all", &["list", "vocabulary", "demo-two", "-s", ""]),
            ["s2", "s3"]
        );
        assert_eq!(
            complete_in("all", &["list", "vocabulary", "-d", "demo-one", "-s", "s1"]),
            ["s1"]
        );
    }

    #[test]
    fn section_values_after_a_comma_keep_the_typed_prefix_and_skip_typed_ids() {
        assert_eq!(
            complete_in(
                "sections",
                &["export", "vocabulary", "demo-sections", "-s", "s01,s0"]
            ),
            [
                "s01,s02", "s01,s03", "s01,s04", "s01,s05", "s01,s06", "s01,s07", "s01,s08",
                "s01,s09"
            ]
        );
        assert_eq!(
            complete_in("all", &["export", "vocabulary", "demo-one", "-s", "s1,"]),
            ["s1,s2"]
        );
        assert_eq!(
            complete_in("all", &["export", "vocabulary", "demo-one", "-ss1,"]),
            ["-ss1,s2"]
        );
        assert_eq!(
            complete_in(
                "all",
                &["export", "vocabulary", "demo-one", "--section=s1,s"]
            ),
            ["--section=s1,s2"]
        );
        assert_eq!(
            complete_in("all", &["export", "vocabulary", "demo-one", "-s", "s1,s2,"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn section_values_work_when_the_section_option_comes_first() {
        assert_eq!(
            complete_in(
                "all",
                &["export", "-t", "eng", "vocabulary", "demo-one", "-s", ""]
            ),
            ["s1", "s2"]
        );
    }

    #[test]
    fn section_values_need_exactly_one_document() {
        // Three documents share the id: none, then one after narrowing.
        assert_eq!(
            complete_in("multi", &["export", "vocabulary", "demo-multi", "-s", ""]),
            Vec::<String>::new()
        );
        assert_eq!(
            complete_in(
                "multi",
                &[
                    "export",
                    "vocabulary",
                    "demo-multi",
                    "--script",
                    "cyrl",
                    "-s",
                    ""
                ]
            ),
            ["s1"]
        );
        assert_eq!(
            complete_in(
                "multi",
                &["export", "vocabulary", "-tpol", "demo-multi", "-s", ""]
            ),
            ["s1"]
        );
        assert_eq!(
            complete_in(
                "multi",
                &["list", "vocabulary", "-lhun", "demo-multi", "-s", ""]
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            complete_in("all", &["export", "vocabulary", "no-such-doc", "-s", ""]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn section_values_need_a_document_and_a_matching_type() {
        // No id typed.
        assert_eq!(
            complete_in("all", &["export", "vocabulary", "-s", ""]),
            Vec::<String>::new()
        );
        // The id belongs to a text document: export of text has no sections to complete.
        assert_eq!(
            complete_in("all", &["export", "text", "demo-prose", "-s", ""]),
            Vec::<String>::new()
        );
        // A vocabulary id of another type.
        assert_eq!(
            complete_in("all", &["export", "model", "demo-one", "-s", ""]),
            Vec::<String>::new()
        );
        // `list vocabulary` means vocabulary documents only.
        assert_eq!(
            complete_in("all", &["list", "vocabulary", "demo-prose", "-s", ""]),
            Vec::<String>::new()
        );
        // An invalid TYPE.
        assert_eq!(
            complete_in("all", &["export", "bogus", "demo-one", "-s", ""]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn file_valued_options_offer_nothing() {
        for words in [
            &["export", "vocabulary", "-o", ""][..],
            &["export", "vocabulary", "--output", ""],
            &["export", "vocabulary", "-ofile"],
            &["export", "vocabulary", "--output=f"],
            &["edit", "vocabulary", "--editor", ""],
            &["edit", "vocabulary", "--editor=e"],
            &["export", "vocabulary", "-p", ""],
        ] {
            assert_eq!(complete_words(words), Vec::<String>::new(), "{words:?}");
        }
    }

    #[test]
    fn force_is_a_flag_and_takes_no_value() {
        // `--force` does not swallow the next word, so the TYPE is still the first positional.
        assert_eq!(complete_words(&["export", "--force", "m"]), ["model"]);
        assert_eq!(
            complete_words(&["export", "--force", "vocabulary", "demo-hs"]),
            ["demo-hsk"]
        );
    }

    #[test]
    fn typed_paths_ignore_the_word_being_completed() {
        let words: Vec<String> = ["--path", "a", "list", "--path", "b", "--path", "c"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            typed_paths(&words),
            [PathBuf::from("a"), PathBuf::from("b")]
        );
    }

    #[test]
    fn typed_paths_understand_the_short_and_attached_forms() {
        let words: Vec<String> = [
            "-p",
            "a",
            "export",
            "-pb",
            "--path=c",
            "--path",
            "d",
            "vocabulary",
            "",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            typed_paths(&words),
            [
                PathBuf::from("a"),
                PathBuf::from("b"),
                PathBuf::from("c"),
                PathBuf::from("d")
            ]
        );
    }
}
