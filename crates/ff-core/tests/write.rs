//! The writer against the parser and the checks of `ff check`.

use std::fs;
use std::path::{Path, PathBuf};

use ff_core::catalog::Catalog;
use ff_core::codes::code_diagnostics;
use ff_core::diag::{Diagnostic, Severity};
use ff_core::model::{Body, DocType, Header, LangScript, Section, VocabularyEntry};
use ff_core::parse::header::{Parsed, parse_text};
use ff_core::write::{LineEnding, WriteError, render, write_file};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ff-cli/tests/fixtures");
const REAL_DATA_DIR: &str = "/Users/jprusaczyk/Documents/Sources/DPurge/phraseforge-data/dat";

const LANGUAGES: &str =
    "type: language\nitems:\n  - { code: deu, name: German }\n  - { code: pol, name: Polish }\n";
const SCRIPTS: &str = "type: script\nitems:\n  - { code: latn, name: Latin }\n";
const GRAMMAR: &str = "\
type: grammar
language: deu
categories:
  - { tag: g, name: Gender, tests: [t], values: [ { tag: m, name: m, tests: [t] }, { tag: f, name: f, tests: [t] } ] }
classes:
  - { tag: N, name: Noun, kind: word, tests: [t], categories: [g] }
";

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn lang(language: &str) -> LangScript {
    LangScript {
        language: language.into(),
        script: "latn".into(),
    }
}

fn header(translation: &str) -> Header {
    Header {
        document: "v".into(),
        doc_type: DocType::Vocabulary,
        description: None,
        data: lang("deu"),
        translation: Some(lang(translation)),
    }
}

fn entry(phrase: &str, grammar: Option<&str>, translations: &[&str]) -> VocabularyEntry {
    VocabularyEntry {
        phrase: phrase.into(),
        grammar: grammar.map(String::from),
        transcription: None,
        translations: translations.iter().map(|t| t.to_string()).collect(),
        notes: Vec::new(),
        line: None,
    }
}

fn sections(entries: Vec<VocabularyEntry>) -> Vec<Section<VocabularyEntry>> {
    vec![Section {
        id: "a01".into(),
        line: None,
        items: entries,
    }]
}

/// What `ff check` reports for `file`: the parse diagnostics of the catalog plus the code and
/// grammar checks, restricted to that file, as sorted text.
fn check_report(dir: &Path, file: &Path) -> Vec<String> {
    let catalog = Catalog::load(&[dir.to_path_buf()]).unwrap();
    let mut all = catalog.diagnostics.clone();
    all.extend(code_diagnostics(&catalog, &[dir.to_path_buf()]));
    sorted_text(all.into_iter().filter(|d| d.path == file).collect())
}

fn sorted_text(diagnostics: Vec<Diagnostic>) -> Vec<String> {
    let mut text: Vec<String> = diagnostics.iter().map(|d| d.to_string()).collect();
    text.sort();
    text
}

fn definitions_dir(name: &str) -> PathBuf {
    let dir = scratch(name);
    fs::write(dir.join("languages.ff"), LANGUAGES).unwrap();
    fs::write(dir.join("scripts.ff"), SCRIPTS).unwrap();
    fs::write(dir.join("grammar.ff"), GRAMMAR).unwrap();
    dir
}

#[test]
fn an_invalid_document_gets_the_diagnostics_of_ff_check() {
    // Canonical text of the document below, written by hand; the undefined translation language,
    // the tag errors and the line without translation are what `ff check` reports for it.
    let text = "document: v\ntype: vocabulary\ndata:\n  language: deu\n  script: latn\ntranslation:\n  language: xxx\n  script: latn\n\n=== a01 ===\nder Hund {N m} = pies\nder Tisch {N zz} = stol\nlonely\n";
    let defs = definitions_dir("parity-defs");
    let full = definitions_dir("parity-full");
    let file = full.join("v.ff");
    fs::write(&file, text).unwrap();
    let expected = check_report(&full, &file);
    assert_eq!(expected.len(), 3, "{expected:#?}");

    let catalog = Catalog::load(&[defs]).unwrap();
    let model = sections(vec![
        entry("der Hund", Some("N m"), &["pies"]),
        entry("der Tisch", Some("N zz"), &["stol"]),
        entry("lonely", None, &[]),
    ]);
    let result = render(
        &file,
        &header("xxx"),
        &Body::Vocabulary(model),
        Some(&catalog),
        LineEnding::Lf,
    );

    let Err(WriteError::Invalid { diagnostics }) = result else {
        panic!("expected an invalid document")
    };
    assert_eq!(sorted_text(diagnostics), expected);
}

#[test]
fn a_valid_document_is_written_and_ff_check_reports_only_the_warnings_the_writer_returned() {
    let defs = definitions_dir("valid-defs");
    let full = definitions_dir("valid-full");
    let file = full.join("v.ff");
    let catalog = Catalog::load(&[defs]).unwrap();
    let model = sections(vec![
        entry("der Hund", Some("N m"), &["pies"]),
        entry("lonely", None, &[]),
    ]);

    let warnings = write_file(
        &file,
        &header("pol"),
        &Body::Vocabulary(model),
        Some(&catalog),
        LineEnding::Lf,
        false,
    )
    .unwrap();

    assert_eq!(warnings.len(), 1);
    assert_eq!(sorted_text(warnings), check_report(&full, &file));
}

#[test]
fn files_are_created_without_overwriting_and_replaced_on_request() {
    let dir = scratch("files");
    let path = dir.join("demo.ff");
    let write = |overwrite: bool, phrase: &str| {
        write_file(
            &path,
            &header("pol"),
            &Body::Vocabulary(sections(vec![entry(phrase, None, &["t"])])),
            None,
            LineEnding::Lf,
            overwrite,
        )
    };

    write(false, "first").unwrap();
    assert!(matches!(
        write(false, "second"),
        Err(WriteError::Exists { .. })
    ));
    assert!(fs::read_to_string(&path).unwrap().contains("first = t"));
    write(true, "second").unwrap();

    assert!(fs::read_to_string(&path).unwrap().contains("second = t"));
    assert!(!dir.join("demo.ff.tmp").exists());
}

/// Writes every document of every type under `dirs` back with the catalog, checks that the result
/// reads back to the same content and that writing again changes nothing. Documents that `ff check`
/// reports errors for are not valid input and are skipped. Returns how many documents of each type
/// were round-tripped.
fn round_trip_all(dirs: &[PathBuf]) -> std::collections::BTreeMap<String, usize> {
    let catalog = Catalog::load(dirs).unwrap();
    let broken: Vec<&Path> = catalog
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.path.as_path())
        .collect();
    let mut done = std::collections::BTreeMap::new();
    for document in &catalog.documents {
        if broken.contains(&document.path.as_path()) {
            continue;
        }
        let first = render(
            &document.path,
            &document.header,
            &document.body,
            Some(&catalog),
            LineEnding::Lf,
        );
        let first = match first {
            Ok(rendered) => rendered,
            // Errors of the code and grammar checks (for example an undefined code) make the
            // document invalid for writing, like for `ff check`.
            Err(WriteError::Invalid { .. }) => continue,
            Err(other) => panic!("{}: {other}", document.path.display()),
        };
        let (parsed, _) = parse_text(&document.path, &first.text);
        let Some(Parsed::Document(reread)) = parsed else {
            panic!("{}: not a document after writing", document.path.display())
        };
        let second = render(
            &document.path,
            &reread.header,
            &reread.body,
            Some(&catalog),
            LineEnding::Lf,
        )
        .unwrap();
        assert_eq!(first.text, second.text, "{}", document.path.display());
        assert_eq!(
            first.warnings,
            second.warnings,
            "{}",
            document.path.display()
        );
        *done
            .entry(document.header.doc_type.to_string())
            .or_insert(0) += 1;
    }
    done
}

#[test]
fn every_valid_fixture_document_of_every_type_round_trips() {
    // The export fixtures use codes that the definitions of `defs` do not declare, so they are a
    // catalog of their own.
    let mut done = round_trip_all(&[
        PathBuf::from(FIXTURES).join("data"),
        PathBuf::from(FIXTURES).join("defs"),
    ]);
    for (doc_type, count) in round_trip_all(&[PathBuf::from(FIXTURES).join("export")]) {
        *done.entry(doc_type).or_insert(0) += count;
    }

    for doc_type in ["vocabulary", "model", "text", "dialog", "inflection"] {
        assert!(
            done.get(doc_type).copied().unwrap_or(0) >= 1,
            "no {doc_type} document was round-tripped: {done:?}"
        );
    }
}

#[test]
#[ignore = "needs the real data directory"]
fn every_valid_real_document_round_trips() {
    let done = round_trip_all(&[PathBuf::from(REAL_DATA_DIR)]);

    assert!(done.values().sum::<usize>() > 100, "{done:?}");
}
